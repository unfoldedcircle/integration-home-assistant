// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Light entity specific logic.

use crate::client::event::convert_ha_onoff_state;
use crate::client::model::EventData;
use crate::errors::ServiceError;
use crate::util::{color_rgb_to_hsv, color_xy_to_hs};
use log::warn;
use serde_json::{Map, Value};
use std::collections::HashMap;
use uc_api::intg::AvailableIntgEntity;
use uc_api::{EntityType, LightFeature, intg::EntityChange};

pub(crate) fn map_light_attributes(
    entity_id: &str,
    state: &str,
    ha_attr: Option<&mut Map<String, Value>>,
) -> Result<Map<String, Value>, ServiceError> {
    let mut attributes = serde_json::Map::with_capacity(2);
    let state = convert_ha_onoff_state(state)?;

    attributes.insert("state".into(), state);

    if let Some(ha_attr) = ha_attr {
        ha_attr
            .remove_entry("brightness")
            .and_then(|(key, value)| match value.is_u64() {
                true => Some((key, value)),
                false => None,
            })
            .map(|(key, value)| attributes.insert(key, value));

        // Color modes in HA are quite confusing...
        match ha_attr.get("color_mode").and_then(|v| v.as_str()) {
            Some("brightness") => {
                // simply ignore, we already got the brightness value
            }
            Some("color_temp") => {
                if let Some(kelvin) = ha_attr.get("color_temp_kelvin").and_then(kelvin_value) {
                    // a light without a (valid) range uses the default range of Home Assistant
                    let range = ColorTempRange::from_ha_attributes(ha_attr).unwrap_or_default();
                    attributes.insert(
                        "color_temperature".into(),
                        Value::Number(range.kelvin_to_percent(kelvin).into()),
                    );
                }
            }
            Some("hs") => {
                // Easiest one since R2 uses HS as well
                extract_hs_color(ha_attr, &mut attributes)?;
            }
            Some("xy") => {
                // First check if HA is so kind to provide hs values.
                // It seems that all color models are provided, but couldn't find documentation
                if !extract_hs_color(ha_attr, &mut attributes)? {
                    // Nope, use xy and convert
                    extract_xy_color(ha_attr, &mut attributes)?;
                }
            }
            Some("rgb") | Some("rgbw") | Some("rgbww") => {
                // Same procedure as for xy and the assumption that HA provides converted color model
                if !extract_hs_color(ha_attr, &mut attributes)? {
                    extract_rgb_color(ha_attr, &mut attributes)?;
                }
            }
            // Some("white") => {} // TODO #7 check if we need to handle white color model
            Some("onoff") => {
                // nothing to do, HA docs: The light can be turned on or off. This mode must be the only supported mode if supported by the light.
            }
            Some("unknown") => {}
            None => {}
            v => {
                warn!(
                    "Unhandled color_mode '{}' in entity {entity_id}, ha_attr: {ha_attr:?}",
                    v.unwrap()
                );
            }
        }
    }

    Ok(attributes)
}

pub(crate) fn light_event_to_entity_change(
    mut data: EventData,
) -> Result<EntityChange, ServiceError> {
    let attributes = map_light_attributes(
        &data.entity_id,
        &data.new_state.state,
        data.new_state.attributes.as_mut(),
    )?;

    Ok(EntityChange {
        device_id: None,
        entity_type: EntityType::Light,
        entity_id: data.entity_id,
        attributes,
    })
}

/// Color temperature range of a light in Kelvin.
///
/// Home Assistant reports the range of each light in the state attributes `min_color_temp_kelvin`
/// and `max_color_temp_kelvin`. The Remote uses a percentage: 0 % is the coldest and 100 % the
/// warmest color of the light. The percentage is linear in mireds, the reciprocal of Kelvin, in
/// which equal steps are about equally visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColorTempRange {
    /// Warmest color temperature of the light.
    pub min_kelvin: u32,
    /// Coldest color temperature of the light.
    pub max_kelvin: u32,
}

impl Default for ColorTempRange {
    /// The range Home Assistant uses for a light which doesn't report one.
    fn default() -> Self {
        Self {
            min_kelvin: 2000,
            max_kelvin: 6535,
        }
    }
}

impl ColorTempRange {
    /// Read the color temperature range from the state attributes of a Home Assistant light.
    ///
    /// Returns `None` if the light doesn't have a range, or if it is not a valid range.
    pub(crate) fn from_ha_attributes(ha_attr: &Map<String, Value>) -> Option<Self> {
        let min_kelvin = ha_attr
            .get("min_color_temp_kelvin")
            .and_then(kelvin_value)?;
        let max_kelvin = ha_attr
            .get("max_color_temp_kelvin")
            .and_then(kelvin_value)?;
        if max_kelvin <= min_kelvin {
            return None;
        }
        Some(Self {
            min_kelvin,
            max_kelvin,
        })
    }

    /// Convert a color temperature in Kelvin to the percentage of the Remote.
    ///
    /// A value outside the range is limited to the range.
    pub(crate) fn kelvin_to_percent(&self, kelvin: u32) -> u8 {
        let kelvin = kelvin.clamp(self.min_kelvin, self.max_kelvin);
        let (cold, warm) = self.mireds();
        ((mired(kelvin) - cold) / (warm - cold) * 100.).round() as u8
    }

    /// Convert a color temperature percentage of the Remote to Kelvin.
    ///
    /// Returns `ServiceError::BadRequest` if the percentage is above 100.
    pub(crate) fn percent_to_kelvin(&self, percent: u64) -> Result<u32, ServiceError> {
        if percent > 100 {
            return Err(ServiceError::BadRequest(format!(
                "Invalid color_temperature value {percent}: Valid: 0..100"
            )));
        }
        let (cold, warm) = self.mireds();
        let mired = cold + (warm - cold) * percent as f64 / 100.;
        let kelvin = (1_000_000. / mired).round() as u32;
        Ok(kelvin.clamp(self.min_kelvin, self.max_kelvin))
    }

    /// The range in mireds: (coldest, warmest).
    fn mireds(&self) -> (f64, f64) {
        (mired(self.max_kelvin), mired(self.min_kelvin))
    }
}

fn mired(kelvin: u32) -> f64 {
    1_000_000. / kelvin as f64
}

/// A color temperature attribute of Home Assistant in Kelvin. `None` if it is not a number of at
/// least 1 Kelvin, e.g. `null` while the light is off.
fn kelvin_value(value: &Value) -> Option<u32> {
    value
        .as_f64()
        .filter(|kelvin| (1.0..=1_000_000.0).contains(kelvin))
        .map(|kelvin| kelvin.round() as u32)
}

pub(crate) fn convert_light_entity(
    entity_id: String,
    state: String,
    ha_attr: &mut Map<String, Value>,
) -> Result<AvailableIntgEntity, ServiceError> {
    let friendly_name = ha_attr.get("friendly_name").and_then(|v| v.as_str());
    let name = HashMap::from([("en".into(), friendly_name.unwrap_or(&entity_id).into())]);

    // handle features
    let mut light_feats = Vec::with_capacity(2);
    // OnOff is default
    light_feats.push(LightFeature::Toggle);

    if let Some(color_modes) = ha_attr
        .get("supported_color_modes")
        .and_then(|v| v.as_array())
    {
        let mut dim = false;
        let mut color = false;
        let mut color_temp = false;
        for color_mode in color_modes {
            match color_mode.as_str().unwrap_or_default() {
                "brightness" => dim = true,
                "color_temp" => {
                    dim = true;
                    color_temp = true;
                }
                "hs" | "rgb" | "rgbw" | "rgbww" | "xy" => {
                    dim = true;
                    color = true;
                }
                &_ => continue,
            };
        }
        if dim {
            light_feats.push(LightFeature::Dim);
        }
        if color {
            light_feats.push(LightFeature::Color);
        }
        if color_temp {
            light_feats.push(LightFeature::ColorTemperature);
        }
    }

    // TODO color entity options: color_temperature_steps - do we get that from HASS? #8

    // convert attributes
    let attributes = Some(map_light_attributes(&entity_id, &state, Some(ha_attr))?);

    Ok(AvailableIntgEntity {
        entity_id,
        device_id: None, // prepared for device_id handling
        entity_type: EntityType::Light,
        device_class: None,
        name,
        icon: None,
        description: None,
        features: Some(light_feats.into_iter().map(|v| v.to_string()).collect()),
        area: None,
        options: None,
        attributes,
    })
}

/// Extract and convert `hs_color` field from the HA attributes.
///
/// Expects an array of two float values containing hue and saturation values.
/// - Hue range: 0..360
/// - Saturation range: 0..100
///
/// # Arguments
///
/// * `ha_attr`: Input Home Assistant light entity attributes
/// * `attributes`: Output R2 light entity attributes
///
/// returns:
/// - true if input value is present and was converted into the output attributes
/// - false if the input value is not present
/// - ServiceError::BadRequest if the input value is in an invalid format
fn extract_hs_color(
    ha_attr: &Map<String, Value>,
    attributes: &mut Map<String, Value>,
) -> Result<bool, ServiceError> {
    if let Some(hs) = ha_attr.get("hs_color").and_then(|v| v.as_array()) {
        if hs.len() != 2 {
            return Err(ServiceError::BadRequest(
                "Invalid hs_color value. Expected array with hue & saturation".into(),
            ));
        }
        // hs values are returned as floats: hue: 0..360, saturation: 0..100
        let hue = hs.first().unwrap().as_f64().unwrap_or_default().round() as u16;
        let saturation = hs.get(1).unwrap().as_f64().unwrap_or_default().round() as f32;
        if hue > 360 || saturation > 100.0 {
            return Err(ServiceError::BadRequest(format!(
                "Invalid hs_color values ({}, {})",
                hue, saturation
            )));
        }
        attributes.insert("hue".into(), Value::Number(hue.into()));
        attributes.insert(
            "saturation".into(),
            Value::Number(((saturation * 255. / 100.).round() as u16).into()),
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Extract and convert `xy_color` field from the HA attributes.
///
/// Expects an array of two float values containing x and y values (0..1).
///
/// # Arguments
///
/// * `ha_attr`: Input Home Assistant light entity attributes
/// * `attributes`: Output R2 light entity attributes
///
/// returns:
/// - true if input value is present and was converted into the output attributes
/// - false if the input value is not present
/// - ServiceError::BadRequest if the input value is in an invalid format
fn extract_xy_color(
    ha_attr: &Map<String, Value>,
    attributes: &mut Map<String, Value>,
) -> Result<bool, ServiceError> {
    if let Some(xy) = ha_attr.get("xy_color").and_then(|v| v.as_array()) {
        if xy.len() != 2 {
            return Err(ServiceError::BadRequest(
                "Invalid xy_color value. Expected array with x & y".into(),
            ));
        }
        // xy values are returned as floats: 0..1
        let x = xy.first().unwrap().as_f64().unwrap_or_default() as f32;
        let y = xy.get(1).unwrap().as_f64().unwrap_or_default() as f32;

        let (hue, saturation) = color_xy_to_hs(x, y, None);
        attributes.insert("hue".into(), Value::Number((hue.round() as u16).into()));
        attributes.insert(
            "saturation".into(),
            Value::Number(((saturation * 255. / 100.).round() as u16).into()),
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Extract and convert `rgb_color` field from the HA attributes.
///
/// Expects an array of three integer values containing r, g, b values (0..255).
///
/// # Arguments
///
/// * `ha_attr`: Input Home Assistant light entity attributes
/// * `attributes`: Output R2 light entity attributes
///
/// returns:
/// - true if input value is present and was converted into the output attributes
/// - false if the input value is not present
/// - ServiceError::BadRequest if the input value is in an invalid format
fn extract_rgb_color(
    ha_attr: &Map<String, Value>,
    attributes: &mut Map<String, Value>,
) -> Result<bool, ServiceError> {
    if let Some(rgb) = ha_attr.get("rgb_color").and_then(|v| v.as_array()) {
        if rgb.len() != 3 {
            return Err(ServiceError::BadRequest(
                "Invalid rgb_color value. Expected array with r,g,b".into(),
            ));
        }
        // rgb values are returned as u16: 0..255
        let r = rgb.first().unwrap().as_u64().unwrap_or_default() as f32;
        let g = rgb.get(1).unwrap().as_u64().unwrap_or_default() as f32;
        let b = rgb.get(2).unwrap().as_u64().unwrap_or_default() as f32;

        let (hue, saturation, _) = color_rgb_to_hsv(r, g, b);
        attributes.insert("hue".into(), Value::Number((hue.round() as u16).into()));
        attributes.insert(
            "saturation".into(),
            Value::Number(((saturation * 255. / 100.).round() as u16).into()),
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::ServiceError;
    use rstest::rstest;
    use serde_json::json;
    use uc_api::{EntityType, LightFeature};

    #[rstest]
    #[case(6535, 0)]
    #[case(4171, 25)]
    #[case(3063, 50)]
    #[case(2702, 63)]
    #[case(2000, 100)]
    fn color_temp_kelvin_to_percent_returns_scaled_values(
        #[case] kelvin: u32,
        #[case] expected: u8,
    ) {
        let range = ColorTempRange::default();

        assert_eq!(expected, range.kelvin_to_percent(kelvin));
    }

    #[rstest]
    #[case(1000, 100)]
    #[case(1999, 100)]
    #[case(6536, 0)]
    #[case(9000, 0)]
    fn color_temp_kelvin_to_percent_limits_a_value_outside_the_range(
        #[case] kelvin: u32,
        #[case] expected: u8,
    ) {
        let range = ColorTempRange::default();

        assert_eq!(expected, range.kelvin_to_percent(kelvin));
    }

    #[rstest]
    #[case(0, 4000)]
    #[case(25, 3322)]
    #[case(50, 2840)]
    #[case(100, 2202)]
    fn color_temp_percent_to_kelvin_uses_the_range_of_the_light(
        #[case] percent: u64,
        #[case] expected: u32,
    ) {
        let range = ColorTempRange {
            min_kelvin: 2202,
            max_kelvin: 4000,
        };

        assert_eq!(Ok(expected), range.percent_to_kelvin(percent));
    }

    #[test]
    fn color_temp_percent_to_kelvin_with_invalid_input_returns_err() {
        let result = ColorTempRange::default().percent_to_kelvin(101);

        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "Invalid value must return BadRequest, but got: {result:?}"
        );
    }

    #[test]
    fn color_temp_percent_survives_the_conversion_to_kelvin_and_back() {
        for range in [
            ColorTempRange::default(),
            ColorTempRange {
                min_kelvin: 2202,
                max_kelvin: 4000,
            },
            ColorTempRange {
                min_kelvin: 2700,
                max_kelvin: 6500,
            },
        ] {
            for percent in 0..=100 {
                let kelvin = range.percent_to_kelvin(percent).unwrap();
                assert_eq!(
                    percent as u8,
                    range.kelvin_to_percent(kelvin),
                    "{percent} % of {range:?} is {kelvin} K"
                );
            }
        }
    }

    #[rstest]
    #[case(json!({"min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 4000}), Some((2202, 4000)))]
    #[case(json!({"min_color_temp_kelvin": 2202.0, "max_color_temp_kelvin": 4000.0}), Some((2202, 4000)))]
    #[case(json!({"min_color_temp_kelvin": 4000, "max_color_temp_kelvin": 4000}), None)]
    #[case(json!({"min_color_temp_kelvin": 0, "max_color_temp_kelvin": 4000}), None)]
    #[case(json!({"min_color_temp_kelvin": null, "max_color_temp_kelvin": 4000}), None)]
    #[case(json!({"max_color_temp_kelvin": 4000}), None)]
    #[case(json!({"min_mireds": 250, "max_mireds": 454}), None)]
    fn color_temp_range_is_read_from_the_light_attributes(
        #[case] ha_attr: Value,
        #[case] expected: Option<(u32, u32)>,
    ) {
        let range = ColorTempRange::from_ha_attributes(ha_attr.as_object().unwrap());

        assert_eq!(
            expected.map(|(min_kelvin, max_kelvin)| ColorTempRange {
                min_kelvin,
                max_kelvin
            }),
            range
        );
    }

    #[test]
    fn convert_light_entity_basic() {
        let entity_id = "light.living_room".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Living Room Light"
        }))
        .unwrap();

        let result = convert_light_entity(entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(entity_id, entity.entity_id);
        assert_eq!(EntityType::Light, entity.entity_type);
        assert_eq!(None, entity.device_class);
        assert_eq!(
            Some(&"Living Room Light".to_string()),
            entity.name.get("en")
        );
        assert!(entity.features.is_some());
        assert!(entity.attributes.is_some());

        // Should have at least the toggle feature
        let features = entity.features.unwrap();
        assert!(features.contains(&LightFeature::Toggle.to_string()));
    }

    #[test]
    fn convert_light_entity_no_friendly_name() {
        let entity_id = "light.bedroom".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({})).unwrap();

        let result = convert_light_entity(entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(Some(&entity_id), entity.name.get("en"));
    }

    #[rstest]
    #[case("on")]
    #[case("off")]
    #[case("unavailable")]
    #[case("unknown")]
    fn convert_light_entity_all_states(#[case] state: &str) {
        let entity_id = format!("light.state_test_{}", state);
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": format!("State Test {}", state)
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state.to_string(), &mut ha_attr);

        assert!(result.is_ok(), "Failed for state: {}", state);
        let entity = result.unwrap();
        assert!(entity.attributes.is_some());
    }

    #[test]
    fn convert_light_entity_with_brightness_only() {
        let entity_id = "light.dimmable".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Dimmable Light",
            "supported_color_modes": ["brightness"]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&LightFeature::Toggle.to_string()));
        assert!(features.contains(&LightFeature::Dim.to_string()));
        assert!(!features.contains(&LightFeature::Color.to_string()));
        assert!(!features.contains(&LightFeature::ColorTemperature.to_string()));
    }

    #[test]
    fn convert_light_entity_with_color_temperature() {
        let entity_id = "light.temp_light".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Temperature Light",
            "supported_color_modes": ["color_temp"]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&LightFeature::Toggle.to_string()));
        assert!(features.contains(&LightFeature::Dim.to_string()));
        assert!(features.contains(&LightFeature::ColorTemperature.to_string()));
        assert!(!features.contains(&LightFeature::Color.to_string()));
    }

    #[rstest]
    #[case("hs")]
    #[case("rgb")]
    #[case("rgbw")]
    #[case("rgbww")]
    #[case("xy")]
    fn convert_light_entity_with_color_modes(#[case] color_mode: &str) {
        let entity_id = format!("light.color_{}", color_mode);
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": format!("Color Light {}", color_mode),
            "supported_color_modes": [color_mode]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Failed for color mode: {}", color_mode);
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&LightFeature::Toggle.to_string()));
        assert!(features.contains(&LightFeature::Dim.to_string()));
        assert!(features.contains(&LightFeature::Color.to_string()));
        assert!(!features.contains(&LightFeature::ColorTemperature.to_string()));
    }

    #[test]
    fn convert_light_entity_with_all_color_modes() {
        let entity_id = "light.full_featured".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Full Featured Light",
            "supported_color_modes": ["brightness", "color_temp", "hs", "rgb", "xy"]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&LightFeature::Toggle.to_string()));
        assert!(features.contains(&LightFeature::Dim.to_string()));
        assert!(features.contains(&LightFeature::Color.to_string()));
        assert!(features.contains(&LightFeature::ColorTemperature.to_string()));
    }

    #[test]
    fn convert_light_entity_no_color_modes() {
        let entity_id = "light.simple".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Simple Light"
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Should only have toggle feature
        assert_eq!(1, features.len());
        assert!(features.contains(&LightFeature::Toggle.to_string()));
    }

    #[test]
    fn convert_light_entity_empty_color_modes() {
        let entity_id = "light.empty_modes".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Empty Modes Light",
            "supported_color_modes": []
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Should only have toggle feature
        assert_eq!(1, features.len());
        assert!(features.contains(&LightFeature::Toggle.to_string()));
    }

    #[test]
    fn convert_light_entity_invalid_color_modes() {
        let entity_id = "light.invalid_modes".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Invalid Modes Light",
            "supported_color_modes": ["unknown_mode", "invalid"]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Should only have toggle feature since no valid modes
        assert_eq!(1, features.len());
        assert!(features.contains(&LightFeature::Toggle.to_string()));
    }

    #[test]
    fn convert_light_entity_structure() {
        let entity_id = "light.structure_test".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Structure Test Light"
        }))
        .unwrap();

        let result = convert_light_entity(entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();

        // Verify required fields
        assert_eq!(entity_id, entity.entity_id);
        assert_eq!(None, entity.device_id);
        assert_eq!(EntityType::Light, entity.entity_type);
        assert_eq!(None, entity.device_class);
        assert_eq!(None, entity.area);
        assert_eq!(None, entity.options);
        assert!(entity.name.contains_key("en"));
        assert!(entity.features.is_some());
        assert!(entity.attributes.is_some());
    }

    #[test]
    fn convert_light_entity_with_brightness_attribute() {
        let entity_id = "light.bright_light".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Bright Light",
            "supported_color_modes": ["brightness"],
            "brightness": 128
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert!(entity.attributes.is_some());

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!("ON")), attributes.get("state"));
        assert_eq!(Some(&json!(128)), attributes.get("brightness"));
    }

    #[test]
    fn convert_light_entity_with_color_attributes() {
        let entity_id = "light.color_light".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Color Light",
            "supported_color_modes": ["hs"],
            "color_mode": "hs",
            "hs_color": [120.0, 75.0]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert!(entity.attributes.is_some());

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!("ON")), attributes.get("state"));
        assert_eq!(Some(&json!(120)), attributes.get("hue"));
        // saturation converted from 0-100 to 0-255 range
        assert_eq!(Some(&json!(191)), attributes.get("saturation"));
    }

    #[test]
    fn convert_light_entity_with_color_temp_attributes() {
        let entity_id = "light.temp_light".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Temperature Light",
            "supported_color_modes": ["color_temp"],
            "color_mode": "color_temp",
            "color_temp_kelvin": 3000,
            "min_color_temp_kelvin": 2202,
            "max_color_temp_kelvin": 4000
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert!(entity.attributes.is_some());

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!("ON")), attributes.get("state"));
        assert_eq!(Some(&json!(41)), attributes.get("color_temperature"));
    }

    #[test]
    fn convert_light_entity_without_a_color_temp_range_uses_the_default_range() {
        let mut ha_attr = serde_json::from_value(json!({
            "supported_color_modes": ["color_temp"],
            "color_mode": "color_temp",
            "color_temp_kelvin": 2702
        }))
        .unwrap();

        let entity =
            convert_light_entity("light.temp_light".into(), "on".into(), &mut ha_attr).unwrap();

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!(63)), attributes.get("color_temperature"));
    }

    #[test]
    fn convert_light_entity_which_is_off_has_no_color_temperature() {
        let mut ha_attr = serde_json::from_value(json!({
            "supported_color_modes": ["color_temp"],
            "color_mode": null,
            "color_temp_kelvin": null,
            "min_color_temp_kelvin": 2000,
            "max_color_temp_kelvin": 6535
        }))
        .unwrap();

        let entity =
            convert_light_entity("light.temp_light".into(), "off".into(), &mut ha_attr).unwrap();

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!("OFF")), attributes.get("state"));
        assert_eq!(None, attributes.get("color_temperature"));
    }

    #[test]
    fn convert_light_entity_mixed_brightness_and_color() {
        let entity_id = "light.mixed".to_string();
        let state = "on".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Mixed Light",
            "supported_color_modes": ["brightness", "hs", "color_temp"]
        }))
        .unwrap();

        let result = convert_light_entity(entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&LightFeature::Toggle.to_string()));
        assert!(features.contains(&LightFeature::Dim.to_string()));
        assert!(features.contains(&LightFeature::Color.to_string()));
        assert!(features.contains(&LightFeature::ColorTemperature.to_string()));
        assert_eq!(4, features.len());
    }
}
