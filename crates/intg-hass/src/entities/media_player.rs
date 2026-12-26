// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Media players. Browsing and searching their media is in [`media`](super::media).

use ha_client::{EntityState, Fields};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tracing::warn;
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, MediaPlayer, MediaPlayerCommand,
    MediaPlayerDeviceClass, MediaPlayerFeature, MediaPlayerState, MediaPlayerUpdate, PlayAction,
    RepeatMode,
};

use super::groups::{Groups, Level};
use super::media::{MAX_ID, image_address};
use super::{Commands, LeftOut, name, supported_features, text};
use crate::clock::Clock;

/// The features of a Remote for the bits of Home Assistant, any of which is enough:
/// <https://developers.home-assistant.io/docs/core/entity/media-player#supported-features>
const FEATURES: [(u64, &[MediaPlayerFeature]); 18] = [
    // Turn on, turn off
    (128 | 256, &[MediaPlayerFeature::OnOff]),
    (4, &[MediaPlayerFeature::Volume]),
    (1024, &[MediaPlayerFeature::VolumeUpDown]),
    (2048, &[MediaPlayerFeature::SelectSource]),
    // Home Assistant cannot toggle it.
    (8, &[MediaPlayerFeature::Mute, MediaPlayerFeature::Unmute]),
    // Pause, play
    (1 | 16384, &[MediaPlayerFeature::PlayPause]),
    (4096, &[MediaPlayerFeature::Stop]),
    (32, &[MediaPlayerFeature::Next]),
    (16, &[MediaPlayerFeature::Previous]),
    (262_144, &[MediaPlayerFeature::Repeat]),
    (32768, &[MediaPlayerFeature::Shuffle]),
    (65536, &[MediaPlayerFeature::SelectSoundMode]),
    (512, &[MediaPlayerFeature::PlayMedia]),
    (2_097_152, &[MediaPlayerFeature::PlayMediaAction]),
    (131_072, &[MediaPlayerFeature::BrowseMedia]),
    (
        4_194_304,
        &[
            MediaPlayerFeature::SearchMedia,
            MediaPlayerFeature::SearchMediaClasses,
        ],
    ),
    (8192, &[MediaPlayerFeature::ClearPlaylist]),
    (2, &[MediaPlayerFeature::Seek]),
];

/// What a player can report at any time, whatever it supports at the moment.
const ALWAYS: [MediaPlayerFeature; 7] = [
    MediaPlayerFeature::MediaDuration,
    MediaPlayerFeature::MediaPosition,
    MediaPlayerFeature::MediaTitle,
    MediaPlayerFeature::MediaArtist,
    MediaPlayerFeature::MediaAlbum,
    MediaPlayerFeature::MediaImageUrl,
    MediaPlayerFeature::MediaType,
];

/// The media classes of Home Assistant. A player does not say which of them it can search for.
const SEARCH_CLASSES: [&str; 19] = [
    "album",
    "app",
    "artist",
    "channel",
    "composer",
    "directory",
    "episode",
    "game",
    "genre",
    "image",
    "movie",
    "music",
    "playlist",
    "podcast",
    "season",
    "track",
    "tv_show",
    "url",
    "video",
];

/// An attribute that should be a text and is none.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NoText {
    pub(super) attribute: &'static str,
    /// What it is instead. The value is not for the log.
    pub(super) kind: &'static str,
}

/// The entity, and what of it Home Assistant should give as a text.
pub(super) fn convert(
    entity: &EntityState,
    server: &str,
    (clock, groups): (&mut Clock, &mut Groups),
    now: OffsetDateTime,
) -> Result<(Entity<MediaPlayer>, Vec<NoText>), LeftOut> {
    let given = &entity.attributes;
    let features = features(given, &groups.features(&entity.entity_id));
    let mut texts = Texts {
        given,
        wrong: Vec::new(),
    };
    let mut update = attributes(entity, &mut texts, server, clock, now)?;
    if features.contains(&MediaPlayerFeature::PlayMediaAction) {
        update = update.play_media_actions([
            PlayAction::PlayNow,
            PlayAction::PlayNext,
            PlayAction::AddToQueue,
            PlayAction::Other("replace".to_owned()),
        ]);
    }
    if features.contains(&MediaPlayerFeature::SearchMediaClasses) {
        update = update.search_media_classes(SEARCH_CLASSES);
    }
    update = groups.attributes(&entity.entity_id, update);
    let mut player = MediaPlayer::entity(&entity.entity_id, name(entity))
        .with_features(features)
        .with_attributes(update);
    if let Some(class) = text(given, "device_class").and_then(device_class) {
        player = player.with_device_class(class);
    }
    Ok((player, texts.wrong))
}

fn features(given: &Fields, of_groups: &[MediaPlayerFeature]) -> Vec<MediaPlayerFeature> {
    let supported = supported_features(given);
    let listed = FEATURES.iter().filter(|(bits, _)| supported & bits != 0);
    let listed = listed.flat_map(|(_, features)| features.iter());
    listed.chain(of_groups).chain(&ALWAYS).copied().collect()
}

fn device_class(class: &str) -> Option<MediaPlayerDeviceClass> {
    Some(match class {
        "receiver" => MediaPlayerDeviceClass::Receiver,
        "set_top_box" => MediaPlayerDeviceClass::SetTopBox,
        "speaker" => MediaPlayerDeviceClass::Speaker,
        "streaming_box" => MediaPlayerDeviceClass::StreamingBox,
        "tv" => MediaPlayerDeviceClass::Tv,
        _ => return None,
    })
}

/// The attributes that are texts. Home Assistant does not check what an integration sets, so a number
/// can come instead of one.
struct Texts<'a> {
    given: &'a Fields,
    wrong: Vec<NoText>,
}

impl Texts<'_> {
    fn get(&mut self, attribute: &'static str) -> Option<String> {
        let value = self.given.get(attribute)?;
        self.read(attribute, value)
    }

    fn list(&mut self, attribute: &'static str) -> Option<Vec<String>> {
        let value = self.given.get(attribute)?;
        let Some(entries) = value.as_array() else {
            if !value.is_null() {
                self.note(attribute, value);
            }
            return None;
        };
        let entries = entries.iter();
        Some(
            entries
                .filter_map(|entry| self.read(attribute, entry))
                .collect(),
        )
    }

    /// A number as text. `None` for anything else that is no text.
    fn read(&mut self, attribute: &'static str, value: &Value) -> Option<String> {
        match value {
            Value::String(text) => return Some(text.clone()),
            Value::Null => return None,
            _ => self.note(attribute, value),
        }
        value.is_number().then(|| value.to_string())
    }

    fn note(&mut self, attribute: &'static str, value: &Value) {
        let kind = match value {
            Value::Null => "null",
            Value::Bool(_) => "a truth value",
            Value::Number(_) => "a number",
            Value::String(_) => "a text",
            Value::Array(_) => "a list",
            Value::Object(_) => "an object",
        };
        self.wrong.push(NoText { attribute, kind });
    }
}

/// The information on the media is cleared when Home Assistant gives none, so that a Remote does not
/// keep that of the media before. Of the others, what is not given is left out.
///
/// The SDK adds the time of a position that has none. That is what `replace_media` is for: after
/// `clear_media` alone the time stays cleared. It does not clear the images, which `clear_media` does.
fn attributes(
    entity: &EntityState,
    texts: &mut Texts<'_>,
    server: &str,
    clock: &mut Clock,
    now: OffsetDateTime,
) -> Result<MediaPlayerUpdate, LeftOut> {
    let state = match entity.state.as_str() {
        "playing" => MediaPlayerState::Playing,
        "paused" => MediaPlayerState::Paused,
        "standby" => MediaPlayerState::Standby,
        "buffering" => MediaPlayerState::Buffering,
        "on" | "idle" => MediaPlayerState::On,
        "off" => MediaPlayerState::Off,
        "unavailable" => MediaPlayerState::Unavailable,
        "unknown" => MediaPlayerState::Unknown,
        other => return Err(LeftOut(format!("unknown state: {other}"))),
    };
    let given = &entity.attributes;
    let time = texts.get("media_position_updated_at");
    let time = time.map(|time| clock.convert(&entity.entity_id, &time, now));
    // Some integrations put a whole address with metadata into the identifier.
    let id = texts.get("media_content_id");
    let id = id.filter(|id| !id.is_empty() && id.chars().count() <= MAX_ID);
    let image = text(given, "entity_picture").and_then(|image| image_address(server, image));

    let mut update = Update(MediaPlayerUpdate::from(state).clear_media().replace_media());
    update.set(
        seconds(given, "media_position"),
        MediaPlayerUpdate::position,
    );
    update.set(time, MediaPlayerUpdate::position_updated_at);
    update.set(
        seconds(given, "media_duration"),
        MediaPlayerUpdate::duration,
    );
    update.set(texts.get("media_title"), MediaPlayerUpdate::title);
    update.set(texts.get("media_artist"), MediaPlayerUpdate::artist);
    update.set(texts.get("media_album_name"), MediaPlayerUpdate::album);
    update.set(texts.get("media_playlist"), MediaPlayerUpdate::playlist);
    update.set(id, MediaPlayerUpdate::media_id);
    update.set(
        texts.get("media_content_type"),
        MediaPlayerUpdate::media_type,
    );
    update.set(image, MediaPlayerUpdate::image_url);

    let volume = given.get("volume_level").and_then(Value::as_f64);
    update.set(volume.map(percent), MediaPlayerUpdate::volume);
    update.set(flag(given, "is_volume_muted"), MediaPlayerUpdate::muted);
    update.set(flag(given, "shuffle"), MediaPlayerUpdate::shuffle);
    let repeat = text(given, "repeat").and_then(repeat_mode);
    update.set(repeat, MediaPlayerUpdate::repeat);
    update.set(texts.get("source"), MediaPlayerUpdate::source);
    update.set(texts.list("source_list"), MediaPlayerUpdate::source_list);
    update.set(texts.get("sound_mode"), MediaPlayerUpdate::sound_mode);
    update.set(
        texts.list("sound_mode_list"),
        MediaPlayerUpdate::sound_mode_list,
    );
    Ok(update.0)
}

struct Update(MediaPlayerUpdate);

impl Update {
    /// Sets an attribute if there is a value for it.
    fn set<T>(
        &mut self,
        value: Option<T>,
        set: impl FnOnce(MediaPlayerUpdate, T) -> MediaPlayerUpdate,
    ) {
        if let Some(value) = value {
            self.0 = set(std::mem::take(&mut self.0), value);
        }
    }
}

fn flag(given: &Fields, key: &str) -> Option<bool> {
    given.get(key).and_then(Value::as_bool)
}

/// Whole seconds. `None` if it is no number, or below 0.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn seconds(given: &Fields, key: &str) -> Option<u32> {
    let seconds = given.get(key)?.as_f64().filter(|seconds| *seconds >= 0.0)?;
    Some(seconds.round() as u32)
}

/// The volume of a Remote from the one of Home Assistant, which is 0 to 1.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn percent(volume: f64) -> u8 {
    (volume * 100.0).round().clamp(0.0, 100.0) as u8
}

fn repeat_mode(mode: &str) -> Option<RepeatMode> {
    Some(match mode.to_lowercase().as_str() {
        "off" => RepeatMode::Off,
        "all" => RepeatMode::All,
        "one" => RepeatMode::One,
        _ => return None,
    })
}

/// Handles the commands of a player, and the requests for its media: a request does not name the player.
pub(super) struct Handler {
    pub(super) commands: Commands,
    pub(super) entity_id: String,
}

/// The service of a command, and its data.
fn service(
    entity_id: &str,
    command: MediaPlayerCommand,
) -> Result<(&'static str, Value), CommandError> {
    Ok(match command {
        MediaPlayerCommand::On => ("turn_on", Value::Null),
        MediaPlayerCommand::Off => ("turn_off", Value::Null),
        MediaPlayerCommand::Toggle => ("toggle", Value::Null),
        MediaPlayerCommand::PlayPause => ("media_play_pause", Value::Null),
        MediaPlayerCommand::Stop => ("media_stop", Value::Null),
        MediaPlayerCommand::Previous => ("media_previous_track", Value::Null),
        MediaPlayerCommand::Next => ("media_next_track", Value::Null),
        MediaPlayerCommand::ClearPlaylist => ("clear_playlist", Value::Null),
        MediaPlayerCommand::Seek { position, .. } => {
            ("media_seek", json!({"seek_position": position}))
        }
        MediaPlayerCommand::Volume(volume) => {
            let level = f64::from(volume) / 100.0;
            ("volume_set", json!({"volume_level": level}))
        }
        MediaPlayerCommand::VolumeUp => ("volume_up", Value::Null),
        MediaPlayerCommand::VolumeDown => ("volume_down", Value::Null),
        MediaPlayerCommand::Mute => ("volume_mute", json!({"is_volume_muted": true})),
        MediaPlayerCommand::Unmute => ("volume_mute", json!({"is_volume_muted": false})),
        MediaPlayerCommand::Repeat(mode) => {
            let mode = match mode {
                RepeatMode::Off => "off",
                RepeatMode::All => "all",
                RepeatMode::One => "one",
                _ => return Err(CommandError::NotImplemented("repeat mode".into())),
            };
            ("repeat_set", json!({"repeat": mode}))
        }
        MediaPlayerCommand::Shuffle(shuffle) => ("shuffle_set", json!({"shuffle": shuffle})),
        MediaPlayerCommand::SelectSource(source) => ("select_source", json!({"source": source})),
        MediaPlayerCommand::SelectSoundMode(mode) => {
            ("select_sound_mode", json!({"sound_mode": mode}))
        }
        MediaPlayerCommand::PlayMedia {
            media_id,
            media_type,
            action,
            ..
        } => {
            // Home Assistant refuses a call without the type, and accepts an empty one. An item of its
            // media library can have an empty one, which a Remote does not send.
            let media_type = media_type.unwrap_or_else(|| {
                warn!(entity_id, "play_media without a media type");
                String::new()
            });
            let mut data = json!({"media_content_id": media_id, "media_content_type": media_type});
            if let Some(action) = action {
                data["enqueue"] = enqueue(&action).into();
            }
            ("play_media", data)
        }
        other => return Err(CommandError::NotImplemented(other.name().into())),
    })
}

fn enqueue(action: &PlayAction) -> &'static str {
    match action {
        PlayAction::PlayNext => "next",
        PlayAction::AddToQueue => "add",
        PlayAction::Other(action) if action == "replace" => "replace",
        _ => "play",
    }
}

impl CommandHandler<MediaPlayer> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<MediaPlayer>,
        command: MediaPlayerCommand,
    ) -> Result<(), CommandError> {
        let id = entity.id();
        let commands = &self.commands;
        let own_volume = matches!(
            command,
            MediaPlayerCommand::Volume(_)
                | MediaPlayerCommand::VolumeUp
                | MediaPlayerCommand::VolumeDown
        );
        let (service, data) = match command {
            MediaPlayerCommand::Join { members, .. } => {
                return commands
                    .change_groups(id, |groups| groups.join(id, &members))
                    .await;
            }
            MediaPlayerCommand::Unjoin => {
                return commands.change_groups(id, |groups| groups.unjoin(id)).await;
            }
            MediaPlayerCommand::UnjoinMembers { members, .. } => {
                return commands
                    .change_groups(id, |groups| groups.remove(id, &members))
                    .await;
            }
            MediaPlayerCommand::SetGroup { members, .. } => {
                return commands
                    .change_groups(id, |groups| groups.set(id, &members))
                    .await;
            }
            MediaPlayerCommand::TransferPlayback { source, .. } => {
                return commands
                    .change_groups(id, |groups| groups.transfer(id, source.as_deref()))
                    .await;
            }
            MediaPlayerCommand::GroupVolume(level) => {
                return commands.change_group_volume(id, Level::Set(level));
            }
            MediaPlayerCommand::GroupVolumeUp => {
                return commands.change_group_volume(id, Level::Up);
            }
            MediaPlayerCommand::GroupVolumeDown => {
                return commands.change_group_volume(id, Level::Down);
            }
            MediaPlayerCommand::GroupMute => return commands.mute_group(id, Some(true)),
            MediaPlayerCommand::GroupUnmute => return commands.mute_group(id, Some(false)),
            MediaPlayerCommand::GroupMuteToggle => return commands.mute_group(id, None),
            command => service(id, command)?,
        };
        let data = match data {
            Value::Object(data) => Some(data),
            _ => None,
        };
        commands.call(id, service, data).await?;
        if own_volume {
            commands.volume_changed(id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::tests::state;

    const PLAYER: &str = "media_player.living_room";
    const SERVER: &str = "http://homeassistant.local:8123";

    fn converted(value: &str, given: Value) -> Result<(Entity<MediaPlayer>, Vec<NoText>), LeftOut> {
        let now = OffsetDateTime::now_utc();
        convert(
            &state(PLAYER, value, given),
            SERVER,
            (&mut Clock::default(), &mut Groups::default()),
            now,
        )
    }

    fn definition(given: Value) -> Value {
        converted("playing", given)
            .expect("a player")
            .0
            .definition()
    }

    /// The attributes, and which of them were no texts.
    fn read(value: &str, given: Value) -> (MediaPlayerUpdate, Vec<NoText>) {
        let entity = state(PLAYER, value, given.clone());
        let given = given.as_object().expect("an object");
        let mut texts = Texts {
            given,
            wrong: Vec::new(),
        };
        let now = OffsetDateTime::now_utc();
        let update = attributes(&entity, &mut texts, SERVER, &mut Clock::default(), now);
        (update.expect("a player"), texts.wrong)
    }

    fn playing(given: Value) -> MediaPlayerUpdate {
        read("playing", given).0
    }

    /// A player that plays something Home Assistant says nothing about.
    fn nothing() -> MediaPlayerUpdate {
        MediaPlayerUpdate::from(MediaPlayerState::Playing)
            .clear_media()
            .replace_media()
    }

    const SEVEN: [&str; 7] = [
        "media_duration",
        "media_position",
        "media_title",
        "media_artist",
        "media_album",
        "media_image_url",
        "media_type",
    ];

    /// The features of a player for these bits, without the seven that are always listed.
    fn listed(supported: &Value) -> Vec<String> {
        let definition = definition(json!({"supported_features": supported}));
        let features = definition["features"].as_array().expect("a list").iter();
        let mut features: Vec<_> = features
            .map(|feature| feature.as_str().expect("a text").to_owned())
            .collect();
        let always = features.split_off(features.len() - SEVEN.len());
        assert_eq!(always, SEVEN, "{supported}");
        features
    }

    #[test]
    fn a_player_has_a_name_a_class_and_no_options() {
        let tv = definition(json!({"friendly_name": "Living Room TV", "device_class": "tv"}));
        let expected = json!({
            "entity_id": PLAYER, "entity_type": "media_player", "name": {"en": "Living Room TV"},
            "features": SEVEN, "device_class": "tv",
        });
        assert_eq!(tv, expected);
        assert_eq!(definition(json!({}))["name"], json!({"en": PLAYER}));
        for class in ["receiver", "set_top_box", "speaker", "streaming_box", "tv"] {
            let player = definition(json!({"device_class": class}));
            assert_eq!(player["device_class"], class);
        }
        for other in [json!("projector"), json!("TV"), json!(1), Value::Null] {
            let player = definition(json!({"device_class": other}));
            assert_eq!(player.get("device_class"), None);
        }
    }

    #[test]
    fn the_features_follow_the_bits() {
        for (supported, expected) in [
            (0, &[][..]),
            (1, &["play_pause"]),
            (2, &["seek"]),
            (4, &["volume"]),
            (8, &["mute", "unmute"]),
            (16, &["previous"]),
            (32, &["next"]),
            (128, &["on_off"]),
            (256, &["on_off"]),
            (384, &["on_off"]),
            (512, &["play_media"]),
            (1024, &["volume_up_down"]),
            (2048, &["select_source"]),
            (4096, &["stop"]),
            (8192, &["clear_playlist"]),
            (16384, &["play_pause"]),
            (32768, &["shuffle"]),
            (65536, &["select_sound_mode"]),
            (131_072, &["browse_media"]),
            (262_144, &["repeat"]),
            // Grouping
            (524_288, &[]),
            (2_097_152, &["play_media_action"]),
            (4_194_304, &["search_media", "search_media_classes"]),
            (4097, &["play_pause", "stop"]),
            (16389, &["volume", "play_pause"]),
        ] {
            assert_eq!(listed(&json!(supported)), expected, "{supported}");
        }
        let all = listed(&json!(8_388_607));
        let expected = [
            "on_off",
            "volume",
            "volume_up_down",
            "select_source",
            "mute",
            "unmute",
            "play_pause",
            "stop",
            "next",
            "previous",
            "repeat",
            "shuffle",
            "select_sound_mode",
            "play_media",
            "play_media_action",
            "browse_media",
            "search_media",
            "search_media_classes",
            "clear_playlist",
            "seek",
        ];
        assert_eq!(all, expected);
        for none in [json!("not_a_number"), json!(-1), json!(4.5), Value::Null] {
            assert_eq!(listed(&none), [""; 0], "{none}");
        }
    }

    #[test]
    fn the_state_follows_home_assistant() {
        for (value, expected) in [
            ("playing", MediaPlayerState::Playing),
            ("paused", MediaPlayerState::Paused),
            ("standby", MediaPlayerState::Standby),
            ("buffering", MediaPlayerState::Buffering),
            ("idle", MediaPlayerState::On),
            ("on", MediaPlayerState::On),
            ("off", MediaPlayerState::Off),
            ("unavailable", MediaPlayerState::Unavailable),
            ("unknown", MediaPlayerState::Unknown),
        ] {
            let expected = MediaPlayerUpdate::from(expected)
                .clear_media()
                .replace_media();
            assert_eq!(read(value, json!({})).0, expected, "{value}");
        }
        for other in ["recording", "PLAYING", ""] {
            assert!(converted(other, json!({})).is_err(), "{other}");
        }
    }

    #[test]
    fn the_information_on_the_media_is_passed_on() {
        let given = json!({
            "volume_level": 0.5, "is_volume_muted": false, "media_title": "Test Song",
            "media_artist": "Test Artist", "media_album_name": "Test Album", "media_playlist": "",
            "media_content_type": "music", "media_duration": 43.544, "media_position": 0.962,
            "media_position_updated_at": "2026-12-15T07:30:00.123456+00:00",
        });
        let expected = nothing()
            .volume(50)
            .muted(false)
            .title("Test Song")
            .artist("Test Artist")
            .album("Test Album")
            .playlist("")
            .media_type("music")
            .duration(44)
            .position(1)
            .position_updated_at("2026-12-15T07:30:00.123456+00:00");
        assert_eq!(playing(given), expected);
    }

    #[test]
    fn a_position_and_a_duration_are_whole_seconds() {
        for (given, expected) in [
            (json!(0), Some(0)),
            (json!(0.5), Some(1)),
            (json!(43.4), Some(43)),
            (json!(1e300), Some(u32::MAX)),
            (json!(-1), None),
            (json!(-0.2), None),
            (json!("12"), None),
            (json!(true), None),
            (Value::Null, None),
        ] {
            let mut update = nothing();
            if let Some(seconds) = expected {
                update = update.position(seconds).duration(seconds);
            }
            let read = playing(json!({"media_position": given, "media_duration": given}));
            assert_eq!(read, update, "{given}");
        }
    }

    #[test]
    fn the_volume_is_a_percentage() {
        for (level, expected) in [
            (0.0, 0),
            (0.004, 0),
            (0.295, 30),
            (1.0, 100),
            (1.7, 100),
            (-0.1, 0),
        ] {
            let read = playing(json!({"volume_level": level}));
            assert_eq!(read, nothing().volume(expected), "{level}");
        }
    }

    #[test]
    fn repeat_shuffle_source_and_sound_mode_are_taken_over() {
        let given = json!({
            "repeat": "one", "shuffle": true, "source": "HDMI 1", "source_list": ["HDMI 1", "Tuner"],
            "sound_mode": "Stereo", "sound_mode_list": [],
        });
        let expected = nothing()
            .repeat(RepeatMode::One)
            .shuffle(true)
            .source("HDMI 1")
            .source_list(["HDMI 1", "Tuner"])
            .sound_mode("Stereo")
            .sound_mode_list([""; 0]);
        assert_eq!(playing(given), expected);
        // What there is no value for is left out, and not cleared.
        let without = json!({
            "volume_level": null, "is_volume_muted": null, "repeat": "some", "shuffle": "on",
            "source": null, "source_list": null, "sound_mode": null, "sound_mode_list": null,
        });
        assert_eq!(read("playing", without), (nothing(), Vec::new()));
    }

    #[test]
    fn the_media_id_is_the_content_id_of_home_assistant() {
        let longest = "ü".repeat(2048);
        for (given, expected) in [
            (
                json!({"media_content_id": "spotify:track:42"}),
                Some("spotify:track:42"),
            ),
            (json!({"media_content_id": 42}), Some("42")),
            (json!({"media_content_id": longest}), Some(longest.as_str())),
            (json!({"media_content_id": "x".repeat(2049)}), None),
            (json!({"media_content_id": ""}), None),
            (json!({"media_content_id": null}), None),
            (
                json!({"media_id": "not an attribute of Home Assistant"}),
                None,
            ),
        ] {
            let expected = match expected {
                Some(id) => nothing().media_id(id),
                None => nothing(),
            };
            assert_eq!(playing(given), expected);
        }
    }

    #[test]
    fn an_image_is_an_address_or_cleared() {
        let picture = |picture: Value| playing(json!({"entity_picture": picture}));
        let path = "/api/media_player_proxy/media_player.living_room?token=abc&cache=1";
        let expected = nothing().image_url(format!("{SERVER}{path}"));
        assert_eq!(picture(json!(path)), expected);
        let other = "https://images.example.com/cover.jpg";
        assert_eq!(picture(json!(other)), nothing().image_url(other));
        for none in [json!(""), json!("cover.jpg"), json!(5), Value::Null] {
            assert_eq!(picture(none), nothing());
        }
    }

    #[test]
    fn a_number_becomes_a_text_and_is_noted_without_its_value() {
        let number = |attribute| NoText {
            attribute,
            kind: "a number",
        };
        let (update, wrong) = read(
            "playing",
            json!({"media_title": 1984, "source_list": ["TV", 1, 2.5]}),
        );
        let expected = nothing().title("1984").source_list(["TV", "1", "2.5"]);
        assert_eq!(update, expected);
        assert_eq!(
            wrong,
            [
                number("media_title"),
                number("source_list"),
                number("source_list")
            ]
        );
        let (update, wrong) = read(
            "playing",
            json!({
                "media_artist": 1, "media_album_name": 2, "media_playlist": 3, "media_content_id": 4,
                "media_content_type": 5, "source": 6, "sound_mode": 7,
            }),
        );
        let expected = nothing()
            .artist("1")
            .album("2")
            .playlist("3")
            .media_id("4")
            .media_type("5")
            .source("6")
            .sound_mode("7");
        assert_eq!(update, expected);
        assert_eq!(wrong.len(), 7);
    }

    #[test]
    fn what_is_neither_a_text_nor_a_number_is_left_out_and_noted() {
        for (value, kind) in [
            (json!(["a"]), "a list"),
            (json!({"a": 1}), "an object"),
            (json!(true), "a truth value"),
        ] {
            let given = json!({"media_title": value, "source": value, "sound_mode_list": ["A", value, null]});
            let (update, wrong) = read("playing", given);
            assert_eq!(update, nothing().sound_mode_list(["A"]), "{kind}");
            let attributes: Vec<_> = wrong.iter().map(|wrong| wrong.attribute).collect();
            assert_eq!(attributes, ["media_title", "source", "sound_mode_list"]);
            assert!(wrong.iter().all(|wrong| wrong.kind == kind));
        }
        let (update, wrong) = read("playing", json!({"source_list": "TV"}));
        assert_eq!((update, wrong[0].kind), (nothing(), "a text"));
    }

    #[test]
    fn an_action_becomes_an_enqueue() {
        let other = |action: &str| PlayAction::Other(action.to_owned());
        for (action, expected) in [
            (PlayAction::PlayNow, "play"),
            (PlayAction::PlayNext, "next"),
            (PlayAction::AddToQueue, "add"),
            (other("replace"), "replace"),
            (other("play_next"), "play"),
            (other(""), "play"),
        ] {
            assert_eq!(enqueue(&action), expected, "{action:?}");
        }
    }
}
