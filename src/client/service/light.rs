// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Light entity specific HA service call logic.

use crate::client::cmd_from_str;
use crate::client::entity::ColorTempRange;
use crate::errors::ServiceError;
use serde_json::{Map, Value, json};
use uc_api::LightCommand;
use uc_api::intg::EntityCommand;

/// Map a light command of the Remote to a Home Assistant service call.
///
/// # Arguments
///
/// * `msg`: the command of the Remote
/// * `color_temp_range`: color temperature range of the light, if known from its state. Used to
///   convert the color temperature percentage of the Remote.
pub(crate) fn handle_light(
    msg: &EntityCommand,
    color_temp_range: Option<ColorTempRange>,
) -> Result<(String, Option<Value>), ServiceError> {
    let cmd: LightCommand = cmd_from_str(&msg.cmd_id)?;

    let result = match cmd {
        LightCommand::On => {
            let mut data = Map::new();
            if let Some(params) = msg.params.as_ref() {
                if let Some(brightness @ 0..=255) =
                    params.get("brightness").and_then(|v| v.as_u64())
                {
                    data.insert("brightness".into(), Value::Number(brightness.into()));
                }
                if let Some(color_temp_pct) =
                    params.get("color_temperature").and_then(|v| v.as_u64())
                {
                    // Without a known range of the light, the default range of Home Assistant
                    // is used.
                    let color_temp_kelvin = color_temp_range
                        .unwrap_or_default()
                        .percent_to_kelvin(color_temp_pct)?;
                    data.insert(
                        "color_temp_kelvin".into(),
                        Value::Number(color_temp_kelvin.into()),
                    );
                }
                if let Some(hue @ 0..=360) = params.get("hue").and_then(|v| v.as_u64())
                    && let Some(saturation @ 0..=255) =
                        params.get("saturation").and_then(|v| v.as_u64())
                {
                    data.insert("hs_color".into(), json!([hue, saturation * 100 / 255]));
                }
            }
            ("turn_on".into(), Some(Value::Object(data)))
        }
        LightCommand::Off => ("turn_off".into(), None),
        LightCommand::Toggle => ("toggle".into(), None),
    };

    Ok(result)
}

#[cfg(test)]
mod tests {
    use crate::client::entity::ColorTempRange;
    use crate::client::service::light::handle_light;
    use crate::errors::ServiceError;
    use rstest::rstest;
    use serde_json::{Value, json};
    use uc_api::EntityType;
    use uc_api::intg::EntityCommand;

    #[rstest]
    #[case("off", "turn_off")]
    #[case("toggle", "toggle")]
    fn command_without_parameters_is_mapped_to_the_home_assistant_service(
        #[case] cmd_id: &str,
        #[case] service: &str,
    ) {
        let cmd = EntityCommand {
            device_id: None,
            entity_type: EntityType::Light,
            entity_id: "light.kitchen".into(),
            cmd_id: cmd_id.into(),
            params: None,
        };

        let result = handle_light(&cmd, None);

        assert_eq!(result.unwrap(), (service.to_string(), None));
    }

    fn light_on(params: Value) -> EntityCommand {
        EntityCommand {
            device_id: None,
            entity_type: EntityType::Light,
            entity_id: "light.kitchen".into(),
            cmd_id: "on".into(),
            params: params.as_object().cloned(),
        }
    }

    #[rstest]
    #[case(0, 4000)]
    #[case(50, 2840)]
    #[case(100, 2202)]
    fn color_temperature_is_set_in_kelvin_within_the_range_of_the_light(
        #[case] percent: u64,
        #[case] kelvin: u32,
    ) {
        let range = ColorTempRange {
            min_kelvin: 2202,
            max_kelvin: 4000,
        };

        let result = handle_light(
            &light_on(json!({"color_temperature": percent})),
            Some(range),
        );

        assert_eq!(
            result.unwrap(),
            (
                "turn_on".to_string(),
                Some(json!({"color_temp_kelvin": kelvin}))
            )
        );
    }

    #[rstest]
    #[case(0, 6535)]
    #[case(50, 3063)]
    #[case(100, 2000)]
    fn color_temperature_of_a_light_without_a_known_range_uses_the_default_range(
        #[case] percent: u64,
        #[case] kelvin: u32,
    ) {
        let result = handle_light(&light_on(json!({"color_temperature": percent})), None);

        assert_eq!(
            result.unwrap(),
            (
                "turn_on".to_string(),
                Some(json!({"color_temp_kelvin": kelvin}))
            )
        );
    }

    #[test]
    fn color_temperature_above_100_percent_returns_err() {
        let result = handle_light(&light_on(json!({"color_temperature": 101})), None);

        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "Invalid value must return BadRequest, but got: {result:?}"
        );
    }

    #[test]
    fn brightness_and_color_temperature_are_set_with_one_call() {
        let cmd = light_on(json!({"brightness": 128, "color_temperature": 63}));

        let result = handle_light(&cmd, None);

        assert_eq!(
            result.unwrap(),
            (
                "turn_on".to_string(),
                Some(json!({"brightness": 128, "color_temp_kelvin": 2691}))
            )
        );
    }
}
