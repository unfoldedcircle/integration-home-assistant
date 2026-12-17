// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Media player entity specific HA service call logic.

use crate::client::entity::GroupPlayers;
use crate::client::{cmd_from_str, get_required_params};
use crate::errors::ServiceError;
use serde_json::{Map, Value, json};
use std::str::FromStr;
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
        // a group command can be more than one service call: see [group_calls]
        MediaPlayerCommand::Join
        | MediaPlayerCommand::Unjoin
        | MediaPlayerCommand::SetGroup
        | MediaPlayerCommand::GroupVolume
        | MediaPlayerCommand::GroupVolumeUp
        | MediaPlayerCommand::GroupVolumeDown
        | MediaPlayerCommand::GroupMute
        | MediaPlayerCommand::GroupUnmute
        | MediaPlayerCommand::GroupMuteToggle
        | MediaPlayerCommand::TransferPlayback => {
            return Err(ServiceError::BadRequest(format!(
                "Unsupported media player command: {}",
                msg.cmd_id
            )));
        }
    };

    Ok(result)
}

/// A Home Assistant service call which changes a group of media players.
#[derive(Debug, PartialEq)]
pub enum GroupCall {
    /// Add the members to the group of the target:
    /// <https://www.home-assistant.io/actions/media_player.join/>
    Join {
        target: String,
        members: Vec<String>,
    },
    /// Every target leaves its group: <https://www.home-assistant.io/actions/media_player.unjoin/>
    Unjoin { targets: Vec<String> },
}

impl GroupCall {
    /// Returns the Home Assistant service name, the target entities and the `service_data` payload.
    pub fn into_service(self) -> (&'static str, Value, Option<Value>) {
        match self {
            GroupCall::Join { target, members } => (
                "join",
                target.into(),
                Some(json!({ "group_members": members })),
            ),
            GroupCall::Unjoin { targets } => ("unjoin", targets.into(), None),
        }
    }
}

/// Map a media player group command to Home Assistant service calls.
///
/// The last group members reported by Home Assistant are used to find the group leader and the
/// players to add and to remove.
///
/// returns: `None` if it's not a group command. The list is empty if there is nothing to change.
pub fn group_calls(
    msg: &EntityCommand,
    players: &GroupPlayers,
) -> Result<Option<Vec<GroupCall>>, ServiceError> {
    let entity_id = &msg.entity_id;
    let current = players.members(entity_id);
    let permanent_group = players.is_permanent_group(entity_id);
    // Home Assistant integrations take a player which follows a leader out of its group if it is
    // the target of a join: the target must be the leader.
    let leader = if permanent_group {
        entity_id
    } else {
        current.first().unwrap_or(entity_id)
    };

    let calls = match MediaPlayerCommand::from_str(&msg.cmd_id) {
        Ok(MediaPlayerCommand::Join) => {
            let mut members = required_group_members(msg)?;
            if members.is_empty() {
                return Err(invalid_group_members());
            }
            members.retain(|id| id != leader);
            vec![GroupCall::Join {
                target: leader.clone(),
                members,
            }]
        }
        Ok(MediaPlayerCommand::Unjoin) => {
            let targets = match group_members(msg)? {
                Some(members) if members.is_empty() => return Err(invalid_group_members()),
                // must not remove a player from another group
                Some(mut members) => {
                    members.retain(|id| current.contains(id));
                    members
                }
                None => vec![entity_id.clone()],
            };
            vec![GroupCall::Unjoin { targets }]
        }
        Ok(MediaPlayerCommand::SetGroup) => {
            let mut members = required_group_members(msg)?;
            members.retain(|id| id != entity_id);
            if permanent_group || leader == entity_id || members.contains(leader) {
                let add = members
                    .iter()
                    .filter(|id| !current.contains(id))
                    .cloned()
                    .collect();
                let remove = current
                    .iter()
                    .filter(|id| *id != entity_id && !members.contains(id))
                    .cloned()
                    .collect();
                vec![
                    GroupCall::Join {
                        target: leader.clone(),
                        members: add,
                    },
                    GroupCall::Unjoin { targets: remove },
                ]
            } else if members.is_empty() {
                vec![GroupCall::Unjoin {
                    targets: vec![entity_id.clone()],
                }]
            } else {
                // Without the leader: the player leaves the group and forms a new one. A join does
                // both. Home Assistant runs service calls concurrently, so don't send an unjoin.
                vec![GroupCall::Join {
                    target: entity_id.clone(),
                    members,
                }]
            }
        }
        _ => return Ok(None),
    };

    Ok(Some(
        calls
            .into_iter()
            .filter(|call| match call {
                GroupCall::Join { members, .. } => !members.is_empty(),
                GroupCall::Unjoin { targets } => !targets.is_empty(),
            })
            .collect(),
    ))
}

fn invalid_group_members() -> ServiceError {
    ServiceError::BadRequest(
        "Invalid or missing params.group_members attribute: a list of entity IDs is required"
            .into(),
    )
}

fn required_group_members(msg: &EntityCommand) -> Result<Vec<String>, ServiceError> {
    group_members(msg)?.ok_or_else(invalid_group_members)
}

/// Get the optional `group_members` parameter: a list of entity IDs.
fn group_members(msg: &EntityCommand) -> Result<Option<Vec<String>>, ServiceError> {
    let Some(value) = msg.params.as_ref().and_then(|p| p.get("group_members")) else {
        return Ok(None);
    };
    value
        .as_array()
        .and_then(|members| {
            members
                .iter()
                .map(|v| v.as_str().filter(|id| !id.is_empty()).map(str::to_string))
                .collect()
        })
        .map(Some)
        .ok_or_else(invalid_group_members)
}

#[cfg(test)]
mod tests {
    use crate::client::entity::{GroupPlayers, SUPPORT_GROUPING};
    use crate::client::service::media_player::{GroupCall, group_calls, handle_media_player};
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

    const LIVING_ROOM: &str = "media_player.living_room";
    const KITCHEN: &str = "media_player.kitchen";
    const BEDROOM: &str = "media_player.bedroom";
    const OFFICE: &str = "media_player.office";
    const DOWNSTAIRS: &str = "media_player.downstairs";

    /// The living room leads a group with the kitchen. The bedroom and the office are another group.
    /// Downstairs is a permanent group of the kitchen and the bedroom.
    fn group_players() -> GroupPlayers {
        let mut players = GroupPlayers::default();
        let mut add = |id: &str, members: &[&str], player_type: &str| {
            let attr = json!({
                "supported_features": SUPPORT_GROUPING,
                "group_members": members,
                "mass_player_type": player_type
            });
            players.update(id, attr.as_object());
        };
        add(LIVING_ROOM, &[LIVING_ROOM, KITCHEN], "player");
        add(KITCHEN, &[LIVING_ROOM, KITCHEN], "player");
        add(BEDROOM, &[BEDROOM, OFFICE], "player");
        add(OFFICE, &[BEDROOM, OFFICE], "player");
        add(DOWNSTAIRS, &[KITCHEN, BEDROOM], "group");
        players
    }

    fn calls(entity_id: &str, cmd_id: &str, params: Value) -> Vec<GroupCall> {
        let mut cmd = new_entity_command(cmd_id, params);
        cmd.entity_id = entity_id.into();
        group_calls(&cmd, &group_players()).unwrap().unwrap()
    }

    fn join(target: &str, members: &[&str]) -> GroupCall {
        GroupCall::Join {
            target: target.into(),
            members: members.iter().map(|id| id.to_string()).collect(),
        }
    }

    fn unjoin(targets: &[&str]) -> GroupCall {
        GroupCall::Unjoin {
            targets: targets.iter().map(|id| id.to_string()).collect(),
        }
    }

    #[rstest]
    #[case(LIVING_ROOM, LIVING_ROOM)]
    // a join on a player which follows a leader would take it out of its group
    #[case(KITCHEN, LIVING_ROOM)]
    #[case(DOWNSTAIRS, DOWNSTAIRS)]
    #[case("media_player.not_grouped", "media_player.not_grouped")]
    fn join_cmd_is_sent_to_the_group_leader(#[case] entity_id: &str, #[case] target: &str) {
        assert_eq!(
            vec![join(target, &["media_player.new"])],
            calls(
                entity_id,
                "join",
                json!({ "group_members": ["media_player.new"] })
            )
        );
    }

    #[test]
    fn join_cmd_leaves_out_the_leader() {
        let params = json!({ "group_members": [LIVING_ROOM, BEDROOM] });
        assert_eq!(
            vec![join(LIVING_ROOM, &[BEDROOM])],
            calls(KITCHEN, "join", params)
        );
        let params = json!({ "group_members": [LIVING_ROOM] });
        assert!(calls(KITCHEN, "join", params).is_empty());
    }

    #[test]
    fn unjoin_cmd_without_members_targets_the_entity() {
        assert_eq!(
            vec![unjoin(&[KITCHEN])],
            calls(KITCHEN, "unjoin", Value::Null)
        );
    }

    #[test]
    fn unjoin_cmd_with_members_does_not_touch_other_groups() {
        let params = json!({ "group_members": [KITCHEN, BEDROOM] });
        assert_eq!(
            vec![unjoin(&[KITCHEN])],
            calls(LIVING_ROOM, "unjoin", params)
        );
        let params = json!({ "group_members": [BEDROOM] });
        assert!(calls(LIVING_ROOM, "unjoin", params).is_empty());
    }

    #[rstest]
    // add and remove, sent to the leader or to a member
    #[case(LIVING_ROOM, &[BEDROOM], vec![join(LIVING_ROOM, &[BEDROOM]), unjoin(&[KITCHEN])])]
    #[case(KITCHEN, &[LIVING_ROOM, BEDROOM], vec![join(LIVING_ROOM, &[BEDROOM])])]
    // no change
    #[case(LIVING_ROOM, &[LIVING_ROOM, KITCHEN], vec![])]
    // play alone
    #[case(LIVING_ROOM, &[], vec![unjoin(&[KITCHEN])])]
    #[case(KITCHEN, &[], vec![unjoin(&[KITCHEN])])]
    // a new group without the leader
    #[case(KITCHEN, &[BEDROOM], vec![join(KITCHEN, &[BEDROOM])])]
    // a permanent group gets new speakers
    #[case(DOWNSTAIRS, &[KITCHEN, OFFICE], vec![join(DOWNSTAIRS, &[OFFICE]), unjoin(&[BEDROOM])])]
    #[case("media_player.not_grouped", &[KITCHEN], vec![join("media_player.not_grouped", &[KITCHEN])])]
    fn set_group_cmd_adds_and_removes_players(
        #[case] entity_id: &str,
        #[case] members: &[&str],
        #[case] expected: Vec<GroupCall>,
    ) {
        let params = json!({ "group_members": members });
        assert_eq!(expected, calls(entity_id, "set_group", params));
    }

    #[test]
    fn group_calls_are_mapped_to_home_assistant_services() {
        assert_eq!(
            (
                "join",
                json!(LIVING_ROOM),
                Some(json!({ "group_members": [KITCHEN] }))
            ),
            join(LIVING_ROOM, &[KITCHEN]).into_service()
        );
        assert_eq!(
            ("unjoin", json!([KITCHEN, BEDROOM]), None),
            unjoin(&[KITCHEN, BEDROOM]).into_service()
        );
    }

    #[test]
    fn other_commands_are_not_group_commands() {
        let cmd = new_entity_command("volume", json!({ "volume": 1 }));
        assert_eq!(None, group_calls(&cmd, &group_players()).unwrap());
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
    #[case("set_group", json!({}))]
    #[case("set_group", json!({ "group_members": "media_player.kitchen" }))]
    fn group_cmd_with_invalid_members_returns_bad_request(
        #[case] cmd_id: &str,
        #[case] params: Value,
    ) {
        let cmd = new_entity_command(cmd_id, params);
        let result = group_calls(&cmd, &group_players());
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
