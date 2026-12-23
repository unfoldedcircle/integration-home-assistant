// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Switch entity specific HA service call logic.

use crate::client::cmd_from_str;
use crate::errors::ServiceError;
use serde_json::Value;
use uc_api::SwitchCommand;
use uc_api::intg::EntityCommand;

pub(crate) fn handle_switch(msg: &EntityCommand) -> Result<(String, Option<Value>), ServiceError> {
    let cmd: SwitchCommand = cmd_from_str(&msg.cmd_id)?;

    let result = match cmd {
        SwitchCommand::On => ("turn_on".to_string(), None),
        SwitchCommand::Off => ("turn_off".to_string(), None),
        SwitchCommand::Toggle => ("toggle".to_string(), None),
    };

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::handle_switch;
    use rstest::rstest;
    use uc_api::EntityType;
    use uc_api::intg::EntityCommand;

    #[rstest]
    #[case("on", "turn_on")]
    #[case("off", "turn_off")]
    #[case("toggle", "toggle")]
    fn command_is_mapped_to_the_home_assistant_service(
        #[case] cmd_id: &str,
        #[case] service: &str,
    ) {
        let cmd = EntityCommand {
            device_id: None,
            entity_type: EntityType::Switch,
            entity_id: "switch.desk_lamp".into(),
            cmd_id: cmd_id.into(),
            params: None,
        };

        let result = handle_switch(&cmd);

        assert_eq!(result.unwrap(), (service.to_string(), None));
    }
}
