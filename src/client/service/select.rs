// Copyright (c) 2025 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Select entity specific HA service call logic.

use crate::client::cmd_from_str;
use crate::errors::ServiceError;
use serde_json::Value;
use uc_api::SelectCommand;
use uc_api::intg::EntityCommand;

pub(crate) fn handle_select(msg: &EntityCommand) -> Result<(String, Option<Value>), ServiceError> {
    let cmd: SelectCommand = cmd_from_str(&msg.cmd_id)?;

    let result = match cmd {
        SelectCommand::SelectOption => {
            // Home Assistant requires the option: it refuses a call without it
            let has_option = msg
                .params
                .as_ref()
                .and_then(|params| params.get("option"))
                .is_some_and(|option| !option.is_null());
            if !has_option {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.option attribute".into(),
                ));
            }
            (
                "select_option".into(),
                msg.params.clone().map(Value::Object),
            )
        }
        SelectCommand::SelectFirst => ("select_first".into(), None),
        SelectCommand::SelectLast => ("select_last".into(), None),
        SelectCommand::SelectNext => ("select_next".into(), msg.params.clone().map(Value::Object)),
        SelectCommand::SelectPrevious => (
            "select_previous".into(),
            msg.params.clone().map(Value::Object),
        ),
    };

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::handle_select;
    use crate::errors::ServiceError;
    use rstest::rstest;
    use serde_json::{Value, json};
    use uc_api::EntityType;
    use uc_api::intg::EntityCommand;

    fn select_command(cmd_id: &str, params: Value) -> EntityCommand {
        EntityCommand {
            device_id: None,
            entity_type: EntityType::Select,
            entity_id: "select.sound_mode".into(),
            cmd_id: cmd_id.into(),
            params: params.as_object().cloned(),
        }
    }

    #[test]
    fn select_option_is_sent_with_the_option() {
        let cmd = select_command("select_option", json!({"option": "Movie"}));

        let result = handle_select(&cmd);

        assert_eq!(
            result.unwrap(),
            (
                "select_option".to_string(),
                Some(json!({"option": "Movie"}))
            )
        );
    }

    #[rstest]
    #[case(Value::Null)]
    #[case(json!({}))]
    #[case(json!({"option": null}))]
    #[case(json!({"cycle": true}))]
    fn select_option_without_an_option_returns_bad_request(#[case] params: Value) {
        let cmd = select_command("select_option", params);

        let result = handle_select(&cmd);

        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "A missing option must return BadRequest, but got: {result:?}"
        );
    }

    #[rstest]
    #[case("select_first", Value::Null, None)]
    #[case("select_last", Value::Null, None)]
    #[case("select_next", json!({"cycle": true}), Some(json!({"cycle": true})))]
    #[case("select_previous", Value::Null, None)]
    fn other_commands_are_mapped_to_their_service(
        #[case] cmd_id: &str,
        #[case] params: Value,
        #[case] service_data: Option<Value>,
    ) {
        let cmd = select_command(cmd_id, params);

        let result = handle_select(&cmd);

        assert_eq!(result.unwrap(), (cmd_id.to_string(), service_data));
    }
}
