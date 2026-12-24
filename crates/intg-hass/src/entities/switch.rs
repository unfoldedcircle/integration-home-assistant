// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Switches and input booleans.

use ha_client::EntityState;
use serde_json::Value;
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, Switch, SwitchCommand, SwitchDeviceClass,
    SwitchFeature, SwitchState,
};

use super::{Commands, LeftOut, name};

pub(super) fn convert(entity: &EntityState) -> Result<Entity<Switch>, LeftOut> {
    let state = match entity.state.as_str() {
        "on" => SwitchState::On,
        "off" => SwitchState::Off,
        "unavailable" => SwitchState::Unavailable,
        "unknown" => SwitchState::Unknown,
        other => return Err(LeftOut(format!("unknown state: {other}"))),
    };
    let switch = Switch::entity(&entity.entity_id, name(entity))
        .with_features([SwitchFeature::Toggle])
        .with_attributes(state);
    let class = entity.attributes.get("device_class");
    Ok(match class.and_then(Value::as_str) {
        Some("outlet") => switch.with_device_class(SwitchDeviceClass::Outlet),
        Some("switch") => switch.with_device_class(SwitchDeviceClass::Switch),
        _ => switch,
    })
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Switch> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Switch>,
        command: SwitchCommand,
    ) -> Result<(), CommandError> {
        let service = match command {
            SwitchCommand::On => "turn_on",
            SwitchCommand::Off => "turn_off",
            SwitchCommand::Toggle => "toggle",
            other => return Err(CommandError::NotImplemented(other.name().into())),
        };
        self.0.call(entity.id(), service, None).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    #[test]
    fn a_switch_has_the_feature_toggle_and_no_options() {
        let entity = state("switch.a", "on", json!({"friendly_name": "A"}));
        let definition = convert(&entity).expect("a switch").definition();
        let expected = json!({
            "entity_id": "switch.a", "entity_type": "switch", "name": {"en": "A"}, "features": ["toggle"],
        });
        assert_eq!(definition, expected);
    }

    #[test]
    fn only_the_device_classes_of_a_remote_are_kept() {
        let class = |class: Value| {
            let entity = state("switch.a", "on", json!({"device_class": class}));
            convert(&entity).expect("a switch").definition()["device_class"].clone()
        };
        assert_eq!(class(json!("outlet")), "outlet");
        assert_eq!(class(json!("switch")), "switch");
        assert_eq!(class(json!("lock")), Value::Null);
        assert_eq!(class(json!(1)), Value::Null);
    }

    #[test]
    fn another_state_cannot_be_converted() {
        for known in ["on", "off", "unavailable", "unknown"] {
            assert!(convert(&state("switch.a", known, json!({}))).is_ok());
        }
        for other in ["", "ON", "broken"] {
            assert!(convert(&state("switch.a", other, json!({}))).is_err());
        }
    }
}
