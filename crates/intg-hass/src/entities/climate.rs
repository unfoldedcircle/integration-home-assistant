// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Climate devices: thermostats, air conditioners.

use ha_client::{EntityState, Fields};
use serde_json::Value;
use tracing::debug;
use ucr_integration::entity::{
    Climate, ClimateCommand, ClimateFeature, ClimateUpdate, CommandError, CommandHandler, Entity,
    EntityHandle, HvacMode,
};

use super::{Commands, name, supported_features};

// https://developers.home-assistant.io/docs/core/entity/climate#supported-features
const TARGET_TEMPERATURE: u64 = 1;

/// The smallest step of the target temperature a Remote takes.
const MIN_STEP: f64 = 0.1;

pub(super) fn convert(entity: &EntityState) -> Entity<Climate> {
    let given = &entity.attributes;
    let climate = Climate::entity(&entity.entity_id, name(entity))
        .with_features(features(given))
        .with_attributes(attributes(entity));
    let climate = match (number(given, "min_temp"), number(given, "max_temp")) {
        (Some(min), Some(max)) => climate.with_temperature_range(min, max),
        _ => climate,
    };
    match number(given, "target_temp_step") {
        Some(step) if step >= MIN_STEP => climate.with_target_temperature_step(step),
        _ => climate,
    }
}

fn number(attributes: &Fields, key: &str) -> Option<f64> {
    attributes.get(key).and_then(Value::as_f64)
}

fn features(attributes: &Fields) -> Vec<ClimateFeature> {
    let modes = attributes.get("hvac_modes").and_then(Value::as_array);
    let modes = modes.into_iter().flatten().filter_map(Value::as_str);
    let mut features: Vec<_> = modes
        .filter_map(|mode| match mode {
            "off" => Some(ClimateFeature::OnOff),
            "heat" => Some(ClimateFeature::Heat),
            "cool" => Some(ClimateFeature::Cool),
            _ => None,
        })
        .collect();
    if supported_features(attributes) & TARGET_TEMPERATURE != 0 {
        features.push(ClimateFeature::TargetTemperature);
    }
    // Home Assistant has no flag for a device that measures the temperature.
    if number(attributes, "current_temperature").is_some() {
        features.push(ClimateFeature::CurrentTemperature);
    }
    features
}

/// What Home Assistant does not give is left out: the entity keeps what it had. A temperature
/// that Home Assistant gives without a value is reported without one.
fn attributes(entity: &EntityState) -> ClimateUpdate {
    let update = ClimateUpdate::new();
    let update = match entity.state.as_str() {
        "off" => update.mode(HvacMode::Off),
        "heat" => update.mode(HvacMode::Heat),
        "cool" => update.mode(HvacMode::Cool),
        "heat_cool" => update.mode(HvacMode::HeatCool),
        "auto" => update.mode(HvacMode::Auto),
        "fan_only" => update.mode(HvacMode::Fan),
        "unavailable" => update.unavailable(),
        "unknown" => update.unknown(),
        // Such as `dry`: the Integration API has no state for it.
        other => {
            let entity_id = &entity.entity_id;
            debug!(entity_id, state = other, "a state without a counterpart");
            update
        }
    };
    let update = match entity.attributes.get("current_temperature") {
        Some(Value::Null) => update.no_current_temperature(),
        Some(value) => match value.as_f64() {
            Some(temperature) => update.current_temperature(temperature),
            None => update,
        },
        None => update,
    };
    match entity.attributes.get("temperature") {
        Some(Value::Null) => update.no_target_temperature(),
        Some(value) => match value.as_f64() {
            Some(temperature) => update.target_temperature(temperature),
            None => update,
        },
        None => update,
    }
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Climate> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Climate>,
        command: ClimateCommand,
    ) -> Result<(), CommandError> {
        let field = |key: &str, value: Value| Some(Fields::from_iter([(key.to_owned(), value)]));
        let (service, data) = match command {
            ClimateCommand::On => ("turn_on", None),
            ClimateCommand::Off => ("turn_off", None),
            ClimateCommand::HvacMode {
                mode, temperature, ..
            } => {
                let data = field("hvac_mode", service_mode(mode)?.into());
                self.0.call(entity.id(), "set_hvac_mode", data).await?;
                // `set_hvac_mode` takes no temperature. The Integration API offers one for the
                // modes heat and cool.
                match temperature.filter(|_| matches!(mode, HvacMode::Heat | HvacMode::Cool)) {
                    Some(value) => ("set_temperature", field("temperature", value.into())),
                    None => return Ok(()),
                }
            }
            ClimateCommand::TargetTemperature(value) => {
                ("set_temperature", field("temperature", value.into()))
            }
            other => return Err(CommandError::NotImplemented(other.name().into())),
        };
        self.0.call(entity.id(), service, data).await
    }
}

/// The mode in Home Assistant.
fn service_mode(mode: HvacMode) -> Result<&'static str, CommandError> {
    Ok(match mode {
        HvacMode::Off => "off",
        HvacMode::Heat => "heat",
        HvacMode::Cool => "cool",
        HvacMode::HeatCool => "heat_cool",
        HvacMode::Auto => "auto",
        HvacMode::Fan => "fan_only",
        _ => return Err(CommandError::BadRequest("unknown hvac_mode".into())),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    fn definition(attributes: Value) -> Value {
        convert(&state("climate.a", "heat", attributes)).definition()
    }

    #[test]
    fn the_features_follow_the_modes_and_the_temperatures() {
        for (given, expected) in [
            (json!({}), json!([])),
            (
                json!({"hvac_modes": ["off", "heat", "cool", "auto", "fan_only"]}),
                json!(["on_off", "heat", "cool"]),
            ),
            (json!({"hvac_modes": ["heat"]}), json!(["heat"])),
            (
                json!({"supported_features": 17}),
                json!(["target_temperature"]),
            ),
            (json!({"supported_features": 2}), json!([])),
            (json!({"supported_features": "1"}), json!([])),
            (
                json!({"current_temperature": 22.5}),
                json!(["current_temperature"]),
            ),
            (json!({"current_temperature": null}), json!([])),
            (json!({"current_temperature": "22"}), json!([])),
        ] {
            assert_eq!(definition(given.clone())["features"], expected, "{given}");
        }
        assert_eq!(definition(json!({})).get("device_class"), None);
    }

    #[test]
    fn the_range_and_the_step_are_the_options() {
        for (given, expected) in [
            (
                json!({"min_temp": 10, "max_temp": 30, "target_temp_step": 0.5}),
                json!({"min_temperature": 10.0, "max_temperature": 30.0, "target_temperature_step": 0.5}),
            ),
            (
                json!({"min_temp": 15.5, "max_temp": 25}),
                json!({"min_temperature": 15.5, "max_temperature": 25.0}),
            ),
            (json!({"min_temp": 15}), Value::Null),
            (json!({"max_temp": 25}), Value::Null),
            (json!({"target_temp_step": 0}), Value::Null),
            // The SDK would refuse the whole entity.
            (json!({"target_temp_step": 0.05}), Value::Null),
            (
                json!({"target_temp_step": 0.1}),
                json!({"target_temperature_step": 0.1}),
            ),
            (json!({"temperature_unit": "°C"}), Value::Null),
        ] {
            assert_eq!(definition(given.clone())["options"], expected, "{given}");
        }
    }

    #[test]
    fn the_state_is_the_mode() {
        let new = ClimateUpdate::new;
        for (value, expected) in [
            ("off", new().mode(HvacMode::Off)),
            ("heat", new().mode(HvacMode::Heat)),
            ("cool", new().mode(HvacMode::Cool)),
            ("heat_cool", new().mode(HvacMode::HeatCool)),
            ("auto", new().mode(HvacMode::Auto)),
            ("fan_only", new().mode(HvacMode::Fan)),
            ("unavailable", new().unavailable()),
            ("unknown", new().unknown()),
            // No state for it: the entity is offered without one.
            ("dry", new()),
        ] {
            let read = attributes(&state("climate.a", value, json!({})));
            assert_eq!(read, expected, "{value}");
        }
    }

    #[test]
    fn temperatures_are_reported_as_given() {
        let read = |given: Value| attributes(&state("climate.a", "heat", given));
        let heat = ClimateUpdate::from(HvacMode::Heat);
        let expected = heat
            .clone()
            .current_temperature(22.6)
            .target_temperature(29.5);
        assert_eq!(
            read(json!({"current_temperature": 22.6, "temperature": 29.5})),
            expected
        );
        let empty = heat
            .clone()
            .no_current_temperature()
            .no_target_temperature();
        assert_eq!(
            read(json!({"current_temperature": null, "temperature": null})),
            empty
        );
        assert_eq!(read(json!({"temperature": "22"})), heat);
    }
}
