// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Lights.

use ha_client::{EntityState, Fields};
use serde_json::{Value, json};
use tracing::debug;
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, Light, LightCommand, LightFeature,
    LightState, LightUpdate,
};

use super::color::{rgb_to_hs, xy_to_hs};
use super::{Commands, LeftOut, name};

pub(super) fn convert(entity: &EntityState) -> Result<Entity<Light>, LeftOut> {
    Ok(Light::entity(&entity.entity_id, name(entity))
        .with_features(features(&entity.attributes))
        .with_attributes(attributes(entity)?))
}

fn features(attributes: &Fields) -> Vec<LightFeature> {
    let (mut dim, mut color, mut color_temperature) = (false, false, false);
    let modes = attributes.get("supported_color_modes");
    for mode in modes.and_then(Value::as_array).into_iter().flatten() {
        match mode.as_str() {
            Some("brightness") => dim = true,
            Some("color_temp") => (dim, color_temperature) = (true, true),
            Some("hs" | "rgb" | "rgbw" | "rgbww" | "xy") => (dim, color) = (true, true),
            _ => {}
        }
    }
    // The feature `on_off`, which every light has, is not listed, as before.
    let mut features = vec![LightFeature::Toggle];
    features.extend(dim.then_some(LightFeature::Dim));
    features.extend(color.then_some(LightFeature::Color));
    features.extend(color_temperature.then_some(LightFeature::ColorTemperature));
    features
}

/// What Home Assistant does not give is left out: the light keeps what it had.
fn attributes(entity: &EntityState) -> Result<LightUpdate, LeftOut> {
    let update = LightUpdate::new().state(match entity.state.as_str() {
        "on" => LightState::On,
        "off" => LightState::Off,
        "unavailable" => LightState::Unavailable,
        "unknown" => LightState::Unknown,
        other => return Err(LeftOut(format!("unknown state: {other}"))),
    });
    let given = &entity.attributes;
    let brightness = given.get("brightness").and_then(Value::as_u64);
    let update = match brightness.and_then(|value| u8::try_from(value).ok()) {
        Some(brightness) => update.brightness(brightness),
        None => update,
    };
    let hs = match given.get("color_mode").and_then(Value::as_str) {
        Some("color_temp") => {
            let kelvin = given.get("color_temp_kelvin").and_then(kelvin);
            let range = ColorTempRange::read(given).unwrap_or_default();
            return Ok(match kelvin {
                Some(kelvin) => update.color_temperature(range.percent(kelvin)),
                None => update,
            });
        }
        // Home Assistant gives `hs_color` for every mode with a colour. The others are a fallback.
        Some("hs") => hs_color(given)?,
        Some("xy") => match hs_color(given)? {
            Some(hs) => Some(hs),
            None => xy_color(given)?,
        },
        Some("rgb" | "rgbw" | "rgbww") => match hs_color(given)? {
            Some(hs) => Some(hs),
            None => rgb_color(given)?,
        },
        Some("brightness" | "onoff" | "unknown") | None => None,
        Some(mode) => {
            debug!(
                entity_id = entity.entity_id,
                mode, "a colour mode without a counterpart"
            );
            None
        }
    };
    Ok(match hs {
        Some((hue, saturation)) => update.hue(hue).saturation(saturation),
        None => update,
    })
}

/// The hue and the saturation of a Remote, from a hue up to 360 and a saturation up to 100.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn scaled(hue: f32, saturation: f32) -> (u16, u8) {
    (
        hue.round() as u16,
        (saturation * 255.0 / 100.0).round() as u8,
    )
}

/// The numbers of an attribute that must have `N` of them. `None` if it is not a list.
fn numbers<const N: usize>(attributes: &Fields, key: &str) -> Result<Option<[f64; N]>, LeftOut> {
    let Some(values) = attributes.get(key).and_then(Value::as_array) else {
        return Ok(None);
    };
    let numbers: Vec<f64> = values
        .iter()
        .map(|value| value.as_f64().unwrap_or_default())
        .collect();
    let count = numbers.len();
    let wrong = |_| LeftOut(format!("{key} has {count} values and not {N}"));
    numbers.try_into().map(Some).map_err(wrong)
}

#[allow(clippy::cast_possible_truncation)]
fn hs_color(attributes: &Fields) -> Result<Option<(u16, u8)>, LeftOut> {
    let Some([hue, saturation]) = numbers(attributes, "hs_color")? else {
        return Ok(None);
    };
    // The saturation is rounded to a whole percent first, as before.
    let (hue, saturation) = (hue.round().max(0.0), saturation.round().max(0.0));
    if hue > 360.0 || saturation > 100.0 {
        return Err(LeftOut("hs_color is out of range".into()));
    }
    Ok(Some(scaled(hue as f32, saturation as f32)))
}

#[allow(clippy::cast_possible_truncation)]
fn xy_color(attributes: &Fields) -> Result<Option<(u16, u8)>, LeftOut> {
    let xy = numbers(attributes, "xy_color")?;
    Ok(xy.map(|[x, y]| {
        let (hue, saturation) = xy_to_hs(x as f32, y as f32);
        scaled(hue, saturation)
    }))
}

#[allow(clippy::cast_possible_truncation)]
fn rgb_color(attributes: &Fields) -> Result<Option<(u16, u8)>, LeftOut> {
    let rgb = numbers(attributes, "rgb_color")?;
    Ok(rgb.map(|[r, g, b]| {
        let (hue, saturation) = rgb_to_hs(r as f32, g as f32, b as f32);
        scaled(hue, saturation)
    }))
}

/// The colour temperatures of a light in kelvin.
///
/// For a Remote they are a percentage: 0 is the coldest and 100 the warmest. It is linear in
/// mireds, one million divided by kelvin, in which equal steps are about equally visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ColorTempRange {
    warmest: u32,
    coldest: u32,
}

impl Default for ColorTempRange {
    /// The range Home Assistant uses for a light that does not report one.
    fn default() -> Self {
        Self {
            warmest: 2000,
            coldest: 6535,
        }
    }
}

impl ColorTempRange {
    /// `None` if the light has no range, or one that is not valid.
    pub(super) fn read(attributes: &Fields) -> Option<Self> {
        let limit = |key| attributes.get(key).and_then(kelvin);
        let (warmest, coldest) = (
            limit("min_color_temp_kelvin")?,
            limit("max_color_temp_kelvin")?,
        );
        (coldest > warmest).then_some(Self { warmest, coldest })
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn percent(self, kelvin: u32) -> u8 {
        let (cold, warm) = (mired(self.coldest), mired(self.warmest));
        let value = mired(kelvin.clamp(self.warmest, self.coldest));
        ((value - cold) / (warm - cold) * 100.0).round() as u8
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn kelvin(self, percent: u8) -> u32 {
        let (cold, warm) = (mired(self.coldest), mired(self.warmest));
        let value = cold + (warm - cold) * f64::from(percent) / 100.0;
        let kelvin = (1_000_000.0 / value).round() as u32;
        kelvin.clamp(self.warmest, self.coldest)
    }
}

fn mired(kelvin: u32) -> f64 {
    1_000_000.0 / f64::from(kelvin)
}

/// `None` if it is no number of at least 1, such as `null` while the light is off.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn kelvin(value: &Value) -> Option<u32> {
    let kelvin = value.as_f64()?;
    let valid = (1.0..=1_000_000.0).contains(&kelvin);
    valid.then(|| kelvin.round() as u32)
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Light> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Light>,
        command: LightCommand,
    ) -> Result<(), CommandError> {
        let (service, data) = match command {
            LightCommand::On {
                brightness,
                hue,
                saturation,
                color_temperature,
                ..
            } => {
                let mut data = Fields::new();
                if let Some(brightness) = brightness {
                    data.insert("brightness".into(), brightness.into());
                }
                if let Some(percent) = color_temperature {
                    // The range of now: the SDK keeps the first handler of an entity.
                    let range = self.0.color_temp_range(entity.id()).unwrap_or_default();
                    data.insert("color_temp_kelvin".into(), range.kelvin(percent).into());
                }
                if let (Some(hue), Some(saturation)) = (hue, saturation) {
                    let percent = u16::from(saturation) * 100 / 255;
                    data.insert("hs_color".into(), json!([hue, percent]));
                }
                ("turn_on", Some(data))
            }
            LightCommand::Off => ("turn_off", None),
            LightCommand::Toggle => ("toggle", None),
            other => return Err(CommandError::NotImplemented(other.name().into())),
        };
        self.0.call(entity.id(), service, data).await
    }
}

#[cfg(test)]
mod tests {
    use ucr_integration::entity::LightUpdate;

    use super::*;
    use crate::entities::tests::state;

    fn definition(attributes: Value) -> Value {
        let light = convert(&state("light.a", "on", attributes));
        light.expect("a light").definition()
    }

    fn on(attributes: Value) -> LightUpdate {
        attributes_of("on", attributes).expect("a light")
    }

    fn attributes_of(value: &str, given: Value) -> Result<LightUpdate, LeftOut> {
        super::attributes(&state("light.a", value, given))
    }

    fn lit() -> LightUpdate {
        LightUpdate::new().state(LightState::On)
    }

    #[test]
    fn the_features_follow_the_supported_colour_modes() {
        for (modes, expected) in [
            (json!(["onoff"]), json!(["toggle"])),
            (json!(["brightness"]), json!(["toggle", "dim"])),
            (
                json!(["color_temp"]),
                json!(["toggle", "dim", "color_temperature"]),
            ),
            (
                json!(["color_temp", "xy"]),
                json!(["toggle", "dim", "color", "color_temperature"]),
            ),
            (json!(["rgbww"]), json!(["toggle", "dim", "color"])),
            (json!(["white", 5]), json!(["toggle"])),
            (json!([]), json!(["toggle"])),
            (Value::Null, json!(["toggle"])),
        ] {
            let light = definition(json!({"supported_color_modes": modes}));
            assert_eq!(light["features"], expected, "{modes}");
            assert_eq!(light.get("device_class"), None);
            assert_eq!(light.get("options"), None);
        }
    }

    #[test]
    fn the_brightness_is_a_whole_number_up_to_255() {
        let brightness = |value: Value| on(json!({"brightness": value}));
        assert_eq!(brightness(json!(128)), lit().brightness(128));
        for other in [json!(256), json!(-1), json!(12.5), json!("5"), Value::Null] {
            assert_eq!(brightness(other), lit());
        }
    }

    #[test]
    fn the_colour_is_hue_and_saturation() {
        let hs = json!({"color_mode": "hs", "hs_color": [120.0, 75.0]});
        assert_eq!(on(hs), lit().hue(120).saturation(191));
        let red = json!({"color_mode": "hs", "hs_color": [360, 100]});
        assert_eq!(on(red), lit().hue(360).saturation(255));
        // `hs_color` goes before the colour of the mode.
        let xy = json!({"color_mode": "xy", "hs_color": [120.0, 75.0], "xy_color": [0.35, 0.35]});
        assert_eq!(on(xy), lit().hue(120).saturation(191));
        let xy = json!({"color_mode": "xy", "hs_color": null, "xy_color": [0.35, 0.35]});
        assert_eq!(on(xy), lit().hue(38).saturation(33));
        for mode in ["rgb", "rgbw", "rgbww"] {
            let rgb = json!({"color_mode": mode, "rgb_color": [0, 0, 255]});
            assert_eq!(on(rgb), lit().hue(240).saturation(255));
        }
        assert_eq!(on(json!({"color_mode": "hs"})), lit());
    }

    #[test]
    fn another_colour_mode_gives_no_colour() {
        for mode in ["brightness", "onoff", "unknown", "white"] {
            let given = json!({"color_mode": mode, "hs_color": [1, 1], "color_temp_kelvin": 3000});
            assert_eq!(on(given), lit(), "{mode}");
        }
    }

    #[test]
    fn a_colour_that_cannot_be_used_leaves_the_light_out() {
        for given in [
            json!({"color_mode": "hs", "hs_color": [120]}),
            json!({"color_mode": "hs", "hs_color": [361, 10]}),
            json!({"color_mode": "hs", "hs_color": [10, 101]}),
            json!({"color_mode": "xy", "xy_color": [0.1, 0.1, 0.1]}),
            json!({"color_mode": "rgb", "rgb_color": [1, 2]}),
        ] {
            assert!(attributes_of("on", given.clone()).is_err(), "{given}");
        }
        assert!(attributes_of("weird", json!({})).is_err());
    }

    #[test]
    fn a_light_that_is_off_reports_only_its_state() {
        let off = json!({"brightness": null, "color_mode": null, "color_temp_kelvin": null, "hs_color": null});
        for (value, expected) in [
            ("off", LightState::Off),
            ("unavailable", LightState::Unavailable),
            ("unknown", LightState::Unknown),
        ] {
            let update = attributes_of(value, off.clone()).expect("a light");
            assert_eq!(update, LightUpdate::from(expected));
        }
    }

    #[test]
    fn the_colour_temperature_is_a_percentage_of_the_range() {
        let light = |kelvin: u32| {
            on(json!({
                "color_mode": "color_temp", "color_temp_kelvin": kelvin, "hs_color": [30, 50],
                "min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 4000,
            }))
        };
        for (kelvin, percent) in [(3000, 41), (5000, 0), (4000, 0), (2202, 100), (1000, 100)] {
            assert_eq!(light(kelvin), lit().color_temperature(percent), "{kelvin}");
        }
        let without = json!({"color_mode": "color_temp", "color_temp_kelvin": 2702});
        assert_eq!(on(without), lit().color_temperature(63));
    }

    #[test]
    fn a_percentage_is_set_in_kelvin() {
        let range = |min: Value, max: Value| {
            let given = json!({"min_color_temp_kelvin": min, "max_color_temp_kelvin": max});
            ColorTempRange::read(given.as_object().expect("an object"))
        };
        let own = range(json!(2202), json!(4000)).expect("a range");
        for (percent, kelvin) in [(0, 4000), (25, 3322), (50, 2840), (100, 2202)] {
            assert_eq!(own.kelvin(percent), kelvin);
        }
        assert_eq!(ColorTempRange::default().kelvin(50), 3063);
        for (min, max) in [
            (json!(4000), json!(4000)),
            (json!(4000), json!(2000)),
            (Value::Null, json!(4000)),
            (json!(0), json!(4000)),
        ] {
            assert_eq!(range(min, max), None);
        }
    }
}
