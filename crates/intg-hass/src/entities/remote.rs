// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Remotes. Home Assistant does not tell which commands one knows, so none are offered.

use std::time::Duration;

use ha_client::{EntityState, Fields};
use serde_json::Value;
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, Remote, RemoteCommand, RemoteFeature,
    RemoteState,
};

use super::{Commands, LeftOut, name};

pub(super) fn convert(entity: &EntityState) -> Result<Entity<Remote>, LeftOut> {
    let state = match entity.state.as_str() {
        "on" => RemoteState::On,
        "off" => RemoteState::Off,
        "unavailable" => RemoteState::Unavailable,
        "unknown" => RemoteState::Unknown,
        other => return Err(LeftOut(format!("unknown state: {other}"))),
    };
    let features = [
        RemoteFeature::SendCmd,
        RemoteFeature::OnOff,
        RemoteFeature::Toggle,
    ];
    Ok(Remote::entity(&entity.entity_id, name(entity))
        .with_features(features)
        .with_attributes(state))
}

/// The data of the service `send_command`. A `repeat` of 1 and no `hold` are what Home Assistant
/// takes when they are missing.
fn send(command: Value, repeat: u32, delay: Option<Duration>, hold: Duration) -> Fields {
    let mut data = Fields::from_iter([("command".to_owned(), command)]);
    if repeat > 1 {
        data.insert("num_repeats".to_owned(), repeat.into());
    }
    if let Some(delay) = delay {
        data.insert("delay_secs".to_owned(), delay.as_secs_f64().into());
    }
    if !hold.is_zero() {
        data.insert("hold_secs".to_owned(), hold.as_secs_f64().into());
    }
    data
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Remote> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Remote>,
        command: RemoteCommand,
    ) -> Result<(), CommandError> {
        let (service, data) = match command {
            RemoteCommand::On => ("turn_on", None),
            RemoteCommand::Off => ("turn_off", None),
            RemoteCommand::Toggle => ("toggle", None),
            RemoteCommand::Send {
                command,
                repeat,
                delay,
                hold,
                ..
            } => {
                if command.trim().is_empty() {
                    return Err(CommandError::BadRequest("empty command".into()));
                }
                let data = send(command.into(), repeat, delay, hold);
                ("send_command", Some(data))
            }
            RemoteCommand::SendSequence {
                sequence,
                repeat,
                delay,
                hold,
                ..
            } => {
                let data = send(sequence.into(), repeat, delay, hold);
                ("send_command", Some(data))
            }
            other => return Err(CommandError::NotImplemented(other.name().into())),
        };
        self.0.call(entity.id(), service, data).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    #[test]
    fn a_remote_has_three_features_and_no_options() {
        let given =
            json!({"friendly_name": "TV", "supported_features": 7, "current_activity": "Movie"});
        let definition = convert(&state("remote.a", "on", given)).expect("a remote");
        let expected = json!({
            "entity_id": "remote.a", "entity_type": "remote", "name": {"en": "TV"},
            "features": ["send_cmd", "on_off", "toggle"],
        });
        assert_eq!(definition.definition(), expected);
    }

    #[test]
    fn another_state_cannot_be_converted() {
        for known in ["on", "off", "unavailable", "unknown"] {
            assert!(convert(&state("remote.a", known, json!({}))).is_ok());
        }
        for other in ["", "ON", "playing"] {
            assert!(convert(&state("remote.a", other, json!({}))).is_err());
        }
    }
}
