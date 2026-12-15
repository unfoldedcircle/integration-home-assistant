// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Media player entity specific HA service call logic.

use crate::client::{cmd_from_str, get_required_params};
use crate::errors::ServiceError;
use serde_json::{Map, Value, json};
use uc_api::MediaPlayerCommand;
use uc_api::intg::EntityCommand;

pub fn handle_media_player(msg: &EntityCommand) -> Result<(String, Option<Value>), ServiceError> {
    let cmd: MediaPlayerCommand = cmd_from_str(&msg.cmd_id)?;

    let result = match cmd {
        MediaPlayerCommand::On => ("turn_on".into(), None),
        MediaPlayerCommand::Off => ("turn_off".into(), None),
        MediaPlayerCommand::Toggle => ("toggle".into(), None),
        MediaPlayerCommand::PlayPause => ("media_play_pause".into(), None),
        MediaPlayerCommand::Stop => ("media_stop".into(), None),
        MediaPlayerCommand::Previous => ("media_previous_track".into(), None),
        MediaPlayerCommand::Next => ("media_next_track".into(), None),
        MediaPlayerCommand::Seek => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            // TODO test and verify seeking! Docs says: platform dependent...
            if let Some(value) = params.get("media_position").and_then(|v| v.as_u64()) {
                data.insert("seek_position".into(), value.into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.media_position attribute".into(),
                ));
            }
            ("media_seek".into(), Some(data.into()))
        }
        MediaPlayerCommand::Volume => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(volume @ 0..=100) = params.get("volume").and_then(|v| v.as_u64()) {
                data.insert("volume_level".into(), (volume as f64 / 100_f64).into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.volume attribute".into(),
                ));
            }
            ("volume_set".into(), Some(data.into()))
        }
        MediaPlayerCommand::VolumeUp => ("volume_up".into(), None),
        MediaPlayerCommand::VolumeDown => ("volume_down".into(), None),
        MediaPlayerCommand::FastForward
        | MediaPlayerCommand::Rewind
        | MediaPlayerCommand::MuteToggle => {
            return Err(ServiceError::BadRequest("Not supported".into()));
        }
        MediaPlayerCommand::Mute => (
            "volume_mute".into(),
            Some(json!({ "is_volume_muted": true })),
        ),
        MediaPlayerCommand::Unmute => (
            "volume_mute".into(),
            Some(json!({ "is_volume_muted": false })),
        ),
        MediaPlayerCommand::Repeat => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(repeat) = params.get("repeat").and_then(|v| v.as_str()) {
                data.insert("repeat".into(), repeat.to_lowercase().into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.repeat attribute".into(),
                ));
            }
            ("repeat_set".into(), Some(data.into()))
        }
        MediaPlayerCommand::Shuffle => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(shuffle) = params.get("shuffle").and_then(|v| v.as_bool()) {
                data.insert("shuffle".into(), shuffle.into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.shuffle attribute".into(),
                ));
            }
            ("shuffle_set".into(), Some(data.into()))
        }
        // TODO can we find out related HA entities and forward the command to these? Would we very convenient for the user!
        // E.g. the remote entity which usually comes with a media-player entity as for ATV or LG TV
        MediaPlayerCommand::ChannelUp
        | MediaPlayerCommand::ChannelDown
        | MediaPlayerCommand::CursorUp
        | MediaPlayerCommand::CursorDown
        | MediaPlayerCommand::CursorLeft
        | MediaPlayerCommand::CursorRight
        | MediaPlayerCommand::CursorEnter
        | MediaPlayerCommand::FunctionRed
        | MediaPlayerCommand::FunctionGreen
        | MediaPlayerCommand::FunctionYellow
        | MediaPlayerCommand::FunctionBlue
        | MediaPlayerCommand::Home
        | MediaPlayerCommand::Menu
        | MediaPlayerCommand::Back
        | MediaPlayerCommand::Digit_0
        | MediaPlayerCommand::Digit_1
        | MediaPlayerCommand::Digit_2
        | MediaPlayerCommand::Digit_3
        | MediaPlayerCommand::Digit_4
        | MediaPlayerCommand::Digit_5
        | MediaPlayerCommand::Digit_6
        | MediaPlayerCommand::Digit_7
        | MediaPlayerCommand::Digit_8
        | MediaPlayerCommand::Digit_9
        | MediaPlayerCommand::Guide
        | MediaPlayerCommand::Info
        | MediaPlayerCommand::Record
        | MediaPlayerCommand::MyRecordings
        | MediaPlayerCommand::Live
        | MediaPlayerCommand::Eject
        | MediaPlayerCommand::OpenClose
        | MediaPlayerCommand::AudioTrack
        | MediaPlayerCommand::Subtitle
        | MediaPlayerCommand::ContextMenu
        | MediaPlayerCommand::Settings => {
            return Err(ServiceError::BadRequest("Not supported".into()));
        }
        // https://developers.home-assistant.io/docs/core/entity/media-player/#select-source
        MediaPlayerCommand::SelectSource => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(source) = params.get("source").and_then(|v| v.as_str()) {
                data.insert("source".into(), source.into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.source attribute".into(),
                ));
            }
            ("select_source".into(), Some(data.into()))
        }
        // https://developers.home-assistant.io/docs/core/entity/media-player/#select-sound-mode
        MediaPlayerCommand::SelectSoundMode => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(mode) = params.get("mode").and_then(|v| v.as_str()) {
                data.insert("sound_mode".into(), mode.into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.mode attribute".into(),
                ));
            }
            ("select_sound_mode".into(), Some(data.into()))
        }
        // https://developers.home-assistant.io/docs/core/entity/media-player/#play-media
        MediaPlayerCommand::PlayMedia => {
            let mut data = Map::new();
            let params = get_required_params(msg)?;
            if let Some(media_id) = params.get("media_id").and_then(|v| v.as_str()) {
                data.insert("media_content_id".into(), media_id.into());
            } else {
                return Err(ServiceError::BadRequest(
                    "Invalid or missing params.media_id attribute".into(),
                ));
            }
            if let Some(media_type) = params.get("media_type").and_then(|v| v.as_str()) {
                data.insert("media_content_type".into(), media_type.into());
            }
            if let Some(action) = params.get("play_media_action").and_then(|v| v.as_str()) {
                let enqueue = match action {
                    "PLAY_NOW" => "play",
                    "PLAY_NEXT" => "next",
                    "ADD_TO_QUEUE" => "add",
                    "replace" => "replace",
                    _ => "play",
                };
                data.insert("enqueue".into(), enqueue.into());
            }
            ("play_media".into(), Some(data.into()))
        }
        MediaPlayerCommand::ClearPlaylist => ("clear_playlist".into(), None),
        // https://www.home-assistant.io/actions/media_player.join/
        MediaPlayerCommand::Join => {
            let members = group_members(msg)?.ok_or_else(|| {
                ServiceError::BadRequest("Invalid or missing params.group_members attribute".into())
            })?;
            ("join".into(), Some(json!({ "group_members": members })))
        }
        // https://www.home-assistant.io/actions/media_player.unjoin/
        // The players to remove are the target of the service call: see [unjoin_targets].
        MediaPlayerCommand::Unjoin => {
            group_members(msg)?;
            ("unjoin".into(), None)
        }
    };

    Ok(result)
}

/// The players to remove from a group with an `unjoin` command: the `group_members` parameter.
///
/// Home Assistant removes the players which are the target of the `media_player.unjoin` action.
///
/// returns: `None` if it's not an `unjoin` command with a `group_members` parameter: the entity
/// of the command leaves its group.
pub fn unjoin_targets(msg: &EntityCommand) -> Result<Option<Vec<String>>, ServiceError> {
    if msg.cmd_id != MediaPlayerCommand::Unjoin.as_ref() {
        return Ok(None);
    }
    group_members(msg)
}

/// Get the optional `group_members` parameter: a non-empty list of entity IDs.
fn group_members(msg: &EntityCommand) -> Result<Option<Vec<String>>, ServiceError> {
    let Some(value) = msg.params.as_ref().and_then(|p| p.get("group_members")) else {
        return Ok(None);
    };
    let members: Option<Vec<String>> = value.as_array().and_then(|members| {
        members
            .iter()
            .map(|v| v.as_str().filter(|id| !id.is_empty()).map(str::to_string))
            .collect()
    });
    match members {
        Some(members) if !members.is_empty() => Ok(Some(members)),
        _ => Err(ServiceError::BadRequest(
            "Invalid params.group_members attribute: a list of entity IDs is required".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use crate::client::service::media_player::{handle_media_player, unjoin_targets};
    use crate::errors::ServiceError;
    use rstest::rstest;
    use serde_json::{Map, Value, json};
    use uc_api::EntityType;
    use uc_api::intg::EntityCommand;

    fn new_entity_command(cmd_id: impl Into<String>, params: Value) -> EntityCommand {
        EntityCommand {
            device_id: None,
            entity_type: EntityType::MediaPlayer,
            entity_id: "test".into(),
            cmd_id: cmd_id.into(),
            params: if params.is_object() {
                Some(params.as_object().unwrap().clone())
            } else {
                None
            },
        }
    }

    #[test]
    fn join_cmd_returns_the_group_members() {
        let cmd = new_entity_command(
            "join",
            json!({ "group_members": ["media_player.kitchen", "media_player.bedroom"] }),
        );

        let (service, data) = handle_media_player(&cmd).unwrap();

        assert_eq!("join", &service);
        assert_eq!(
            Some(json!({ "group_members": ["media_player.kitchen", "media_player.bedroom"] })),
            data
        );
        assert_eq!(None, unjoin_targets(&cmd).unwrap());
    }

    #[test]
    fn unjoin_cmd_without_members_targets_the_entity() {
        let cmd = new_entity_command("unjoin", Value::Null);

        let (service, data) = handle_media_player(&cmd).unwrap();

        assert_eq!("unjoin", &service);
        assert_eq!(None, data);
        assert_eq!(None, unjoin_targets(&cmd).unwrap());
    }

    #[test]
    fn unjoin_cmd_with_members_targets_the_members() {
        let cmd = new_entity_command(
            "unjoin",
            json!({ "group_members": ["media_player.bedroom"] }),
        );

        let (service, data) = handle_media_player(&cmd).unwrap();

        assert_eq!("unjoin", &service);
        assert_eq!(None, data);
        assert_eq!(
            Some(vec!["media_player.bedroom".to_string()]),
            unjoin_targets(&cmd).unwrap()
        );
    }

    #[rstest]
    #[case("join", Value::Null)]
    #[case("join", json!({}))]
    #[case("join", json!({ "group_members": [] }))]
    #[case("join", json!({ "group_members": "media_player.kitchen" }))]
    #[case("join", json!({ "group_members": ["media_player.kitchen", 1] }))]
    #[case("join", json!({ "group_members": [""] }))]
    #[case("unjoin", json!({ "group_members": [] }))]
    #[case("unjoin", json!({ "group_members": "media_player.kitchen" }))]
    fn group_cmd_with_invalid_members_returns_bad_request(
        #[case] cmd_id: &str,
        #[case] params: Value,
    ) {
        let cmd = new_entity_command(cmd_id, params);
        let result = handle_media_player(&cmd);
        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "{result:?}"
        );
    }

    #[rstest]
    #[case(json!(0), json!(0.0))]
    #[case(json!(1), json!(0.01))]
    #[case(json!(50), json!(0.5))]
    #[case(json!(100), json!(1.0))]
    fn volume_cmd_returns_proper_request(#[case] volume: Value, #[case] output: Value) {
        let cmd = new_entity_command("volume", json!({ "volume": volume }));
        let result = handle_media_player(&cmd);

        assert!(
            result.is_ok(),
            "Valid value must return Ok, but got: {:?}",
            result.unwrap_err()
        );
        let (cmd, param) = result.unwrap();
        assert_eq!("volume_set", &cmd);
        assert!(param.is_some(), "Param object missing");

        let params = param.unwrap();
        let actual_volume = params
            .get("volume_level")
            .and_then(|v| v.as_f64())
            .expect("volume_level missing or not a float");

        let expected_volume = output
            .as_f64()
            .expect("Expected output case must be a float");

        assert!(
            (actual_volume - expected_volume).abs() < f64::EPSILON,
            "Volume mismatch: expected {}, got {}",
            expected_volume,
            actual_volume
        );
    }

    #[rstest]
    #[case(json!(-1))]
    #[case(json!(0.0))]
    #[case(json!(50.0))]
    #[case(json!(101))]
    #[case(json!(200))]
    #[case(json!(true))]
    #[case(json!(false))]
    fn volume_cmd_with_invalid_volume_param_returns_bad_request(#[case] volume: Value) {
        let cmd = new_entity_command("volume", json!({ "volume": volume }));
        let result = handle_media_player(&cmd);

        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "Invalid value must return BadRequest, but got: {:?}",
            result
        );
    }

    #[rstest]
    #[case(Value::Null)]
    #[case(Value::Object(Map::new()))]
    fn volume_cmd_with_invalid_param_object_returns_bad_request(#[case] params: Value) {
        let cmd = new_entity_command("volume", params);
        let result = handle_media_player(&cmd);

        assert!(
            matches!(result, Err(ServiceError::BadRequest(_))),
            "Invalid value must return BadRequest, but got: {:?}",
            result
        );
    }
}
