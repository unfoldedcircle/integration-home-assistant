// Copyright (c) 2022 {person OR org} <{email}>
// SPDX-License-Identifier: MPL-2.0

//! Media player entity specific logic.

use crate::client::event::convert_ha_onoff_state;
use crate::client::model::EventData;
use crate::client::set_album_art_proxy;
use crate::errors::ServiceError;
use crate::util::json;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use uc_api::intg::{AvailableIntgEntity, EntityChange};
use uc_api::{
    EntityType, MediaClass, MediaPlayAction, MediaPlayerAttribute, MediaPlayerDeviceClass,
    MediaPlayerFeature,
};
use url::Url;

// https://developers.home-assistant.io/docs/core/entity/media-player#supported-features
// https://github.com/home-assistant/core/blob/dev/homeassistant/components/media_player/const.py
pub const SUPPORT_PAUSE: u32 = 1;
pub const SUPPORT_SEEK: u32 = 2;
pub const SUPPORT_VOLUME_SET: u32 = 4;
pub const SUPPORT_VOLUME_MUTE: u32 = 8;
pub const SUPPORT_PREVIOUS_TRACK: u32 = 16;
pub const SUPPORT_NEXT_TRACK: u32 = 32;

pub const SUPPORT_TURN_ON: u32 = 128;
pub const SUPPORT_TURN_OFF: u32 = 256;
pub const SUPPORT_PLAY_MEDIA: u32 = 512;
pub const SUPPORT_VOLUME_STEP: u32 = 1024;
pub const SUPPORT_SELECT_SOURCE: u32 = 2048;
pub const SUPPORT_STOP: u32 = 4096;
pub const SUPPORT_CLEAR_PLAYLIST: u32 = 8192;
pub const SUPPORT_PLAY: u32 = 16384;
pub const SUPPORT_SHUFFLE_SET: u32 = 32768;
pub const SUPPORT_SELECT_SOUND_MODE: u32 = 65536;
pub const SUPPORT_BROWSE_MEDIA: u32 = 131072;
pub const SUPPORT_REPEAT_SET: u32 = 262144;
pub const SUPPORT_GROUPING: u32 = 524288;
pub const SUPPORT_MEDIA_ENQUEUE: u32 = 2097152;
pub const SUPPORT_SEARCH_MEDIA: u32 = 4194304;

pub(crate) fn map_media_player_attributes(
    server: &Url,
    _entity_id: &str,
    state: &str,
    ha_attr: Option<&mut Map<String, Value>>,
) -> Result<Map<String, Value>, ServiceError> {
    let mut attributes = serde_json::Map::with_capacity(8);

    let state = match state {
        "playing" | "paused" | "standby" | "buffering" => state.to_uppercase().into(),
        "idle" => "ON".into(),
        _ => convert_ha_onoff_state(state)?,
    };
    attributes.insert("state".into(), state);

    if let Some(ha_attr) = ha_attr {
        if let Some(value) = ha_attr.get("volume_level").and_then(|v| v.as_f64()) {
            attributes.insert("volume".into(), ((value * 100.0).round() as u64).into());
        }
        json::move_value(ha_attr, &mut attributes, "is_volume_muted", "muted");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_position");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_position_updated_at");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_duration");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_title");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_artist");
        json::move_value_or_null(ha_attr, &mut attributes, "media_album_name", "media_album");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_playlist");
        json::move_entry_or_null(ha_attr, &mut attributes, "media_id");
        if let Some(value) = ha_attr.get("media_content_type").and_then(|v| v.as_str()) {
            attributes.insert("media_type".into(), value.into());
        } else {
            attributes.insert("media_type".into(), Value::Null);
        }
        json::move_entry(ha_attr, &mut attributes, "shuffle");
        if let Some(value) = ha_attr.get("repeat").and_then(|v| v.as_str()) {
            attributes.insert("repeat".into(), value.to_uppercase().into());
        }
        json::move_entry(ha_attr, &mut attributes, "source");
        json::move_entry(ha_attr, &mut attributes, "source_list");
        json::move_entry(ha_attr, &mut attributes, "sound_mode");
        json::move_entry(ha_attr, &mut attributes, "sound_mode_list");

        if let Some(value) = ha_attr.get("entity_picture").and_then(|v| v.as_str())
            && let Some(url) = set_album_art_proxy(server, value)
        {
            attributes.insert("media_image_url".into(), url.into());
        } else {
            attributes.insert("media_image_url".into(), Value::Null);
        }
    }

    Ok(attributes)
}

/// Maximum number of characters of the fallback name of a group member or candidate.
const MAX_GROUP_MEMBER_NAME_LEN: usize = 64;

/// The Home Assistant media players which can be grouped for synchronous playback.
///
/// Home Assistant only reports the entity IDs of a group, and it doesn't tell which players can
/// be grouped. This cache provides the names of the players and the group candidates: the
/// players of the same integration with the grouping feature, as in the Home Assistant frontend.
///
/// Only the players the integration has received a state from are known.
#[derive(Debug, Default)]
pub(crate) struct GroupPlayers {
    /// Players with the grouping feature. Map: HA entity ID -> friendly name
    players: HashMap<String, Option<String>>,
    /// Permanent groups: players which are a group of other players
    permanent_groups: HashSet<String>,
    /// The current group of a player. Map: HA entity ID -> members, see [Self::members]
    members: HashMap<String, Vec<String>>,
    /// Map: HA media player entity ID -> integration
    platforms: HashMap<String, String>,
    /// The group candidates last reported for a player. Map: HA entity ID -> candidates
    reported: HashMap<String, Value>,
}

impl GroupPlayers {
    /// Set the integrations of the media players from the Home Assistant entity registry.
    ///
    /// Players which are no longer in the entity registry are removed.
    pub(crate) fn set_platforms(&mut self, platforms: HashMap<String, String>) {
        if !platforms.is_empty() {
            self.players.retain(|id, _| platforms.contains_key(id));
            self.permanent_groups
                .retain(|id| platforms.contains_key(id));
            self.members.retain(|id, _| platforms.contains_key(id));
            self.reported.retain(|id, _| platforms.contains_key(id));
        }
        self.platforms = platforms;
    }

    /// Update a player from its Home Assistant state attributes.
    pub(crate) fn update(&mut self, entity_id: &str, ha_attr: Option<&Map<String, Value>>) {
        let Some(ha_attr) = ha_attr else {
            return;
        };
        if supports_grouping(ha_attr) {
            let name = ha_attr
                .get("friendly_name")
                .and_then(|v| v.as_str())
                .filter(|name| !name.is_empty())
                .map(|name| name.chars().take(MAX_GROUP_MEMBER_NAME_LEN).collect());
            self.players.insert(entity_id.to_string(), name);
        } else {
            self.players.remove(entity_id);
            self.reported.remove(entity_id);
        }
        // attribute of the HA Music Assistant integration
        if ha_attr.get("mass_player_type").and_then(|v| v.as_str()) == Some("group") {
            self.permanent_groups.insert(entity_id.to_string());
        }
        if let Some(mut members) = Self::ha_group_members(ha_attr) {
            // A player is a member of its group, not every HA integration reports it. A permanent
            // group is not one of its own speakers.
            if !members.is_empty()
                && self.players.contains_key(entity_id)
                && !self.is_permanent_group(entity_id)
                && !members.iter().any(|id| id == entity_id)
            {
                members.push(entity_id.to_string());
            }
            self.members.insert(entity_id.to_string(), members);
        }
    }

    /// The last known members of the group of a player, the leader first. Empty if it isn't grouped.
    ///
    /// The player itself is included, except for a permanent group.
    pub(crate) fn members(&self, entity_id: &str) -> &[String] {
        self.members
            .get(entity_id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// Whether the player is a group of other players, and not a speaker itself.
    pub(crate) fn is_permanent_group(&self, entity_id: &str) -> bool {
        self.permanent_groups.contains(entity_id)
    }

    /// Get the entity IDs in the Home Assistant `group_members` attribute of a player.
    ///
    /// A group which can't be changed is reported by a player without the grouping feature.
    ///
    /// returns: `None` if the attribute is missing: the player has no group support, or it is
    /// unavailable and its last known group remains valid.
    pub(crate) fn ha_group_members(ha_attr: &Map<String, Value>) -> Option<Vec<String>> {
        let members = ha_attr.get("group_members")?.as_array();
        Some(
            members
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .map(str::to_string)
                .collect(),
        )
    }

    /// Set the `group_members` attribute of a player, and `group_candidates` if it has the grouping
    /// feature.
    ///
    /// The player must have been updated with [Self::update] before.
    ///
    /// # Arguments
    ///
    /// * `entity_id`: HA entity ID of the player
    /// * `attributes`: the attributes of the Integration-API entity
    /// * `changes_only`: only set `group_candidates` if it changed since it was last set
    pub(crate) fn apply(
        &mut self,
        entity_id: &str,
        attributes: &mut Map<String, Value>,
        changes_only: bool,
    ) {
        let members: Vec<Value> = self
            .members(entity_id)
            .iter()
            .map(|id| self.group_member(id))
            .collect();
        attributes.insert(
            MediaPlayerAttribute::GroupMembers.to_string(),
            members.into(),
        );

        if !self.players.contains_key(entity_id) {
            return;
        }
        let candidates = self.group_candidates(entity_id);
        if !changes_only || self.reported.get(entity_id) != Some(&candidates) {
            self.reported
                .insert(entity_id.to_string(), candidates.clone());
            attributes.insert(
                MediaPlayerAttribute::GroupCandidates.to_string(),
                candidates,
            );
        }
    }

    /// The players which can be grouped with the given player: the other players of the same
    /// integration with the grouping feature, without permanent groups, sorted by name.
    fn group_candidates(&self, entity_id: &str) -> Value {
        let Some(platform) = self.platforms.get(entity_id) else {
            return Value::Array(Vec::new());
        };
        let mut candidates: Vec<(&String, &Option<String>)> = self
            .players
            .iter()
            .filter(|(id, _)| {
                id.as_str() != entity_id
                    && self.platforms.get(*id) == Some(platform)
                    && !self.is_permanent_group(id)
            })
            .collect();
        candidates.sort_by_cached_key(|(id, name)| {
            (name.as_ref().map(|n| n.to_lowercase()), id.to_string())
        });
        candidates
            .into_iter()
            .map(|(id, _)| self.group_member(id))
            .collect()
    }

    fn group_member(&self, entity_id: &str) -> Value {
        let mut member = Map::with_capacity(2);
        member.insert("entity_id".into(), entity_id.into());
        if let Some(Some(name)) = self.players.get(entity_id) {
            member.insert("name".into(), name.as_str().into());
        }
        member.into()
    }
}

fn supports_grouping(ha_attr: &Map<String, Value>) -> bool {
    let supported_features = ha_attr
        .get("supported_features")
        .and_then(|v| v.as_u64())
        .unwrap_or_default() as u32;
    supported_features & SUPPORT_GROUPING > 0
}

pub(crate) fn media_player_event_to_entity_change(
    server: &Url,
    mut data: EventData,
) -> Result<EntityChange, ServiceError> {
    let attributes = map_media_player_attributes(
        server,
        &data.entity_id,
        &data.new_state.state,
        data.new_state.attributes.as_mut(),
    )?;

    Ok(EntityChange {
        device_id: None,
        entity_type: EntityType::MediaPlayer,
        entity_id: data.entity_id,
        attributes,
    })
}

pub(crate) fn convert_media_player_entity(
    server: &Url,
    entity_id: String,
    state: String,
    ha_attr: &mut Map<String, Value>,
) -> Result<AvailableIntgEntity, ServiceError> {
    let friendly_name = ha_attr.get("friendly_name").and_then(|v| v.as_str());
    let name = HashMap::from([("en".into(), friendly_name.unwrap_or(&entity_id).into())]);
    let device_class = ha_attr
        .get("device_class")
        .and_then(|v| v.as_str())
        .and_then(|v| MediaPlayerDeviceClass::try_from(v).ok())
        .map(|v| v.to_string());

    // handle features
    let supported_features = ha_attr
        .get("supported_features")
        .and_then(|v| v.as_u64())
        .unwrap_or_default() as u32;
    let mut media_feats = Vec::with_capacity(16);

    if supported_features & (SUPPORT_TURN_ON | SUPPORT_TURN_OFF) > 0 {
        media_feats.push(MediaPlayerFeature::OnOff);
    }
    if supported_features & SUPPORT_VOLUME_SET > 0 {
        media_feats.push(MediaPlayerFeature::Volume);
    }
    if supported_features & SUPPORT_VOLUME_STEP > 0 {
        media_feats.push(MediaPlayerFeature::VolumeUpDown);
    }
    if supported_features & SUPPORT_SELECT_SOURCE > 0 {
        media_feats.push(MediaPlayerFeature::SelectSource);
    }
    if supported_features & SUPPORT_VOLUME_MUTE > 0 {
        // HASS media player doesn't support mute toggle!
        media_feats.push(MediaPlayerFeature::Mute);
        media_feats.push(MediaPlayerFeature::Unmute);
    }
    if supported_features & (SUPPORT_PAUSE | SUPPORT_PLAY) > 0 {
        media_feats.push(MediaPlayerFeature::PlayPause);
    }
    if supported_features & SUPPORT_STOP > 0 {
        media_feats.push(MediaPlayerFeature::Stop);
    }
    if supported_features & SUPPORT_NEXT_TRACK > 0 {
        media_feats.push(MediaPlayerFeature::Next);
    }
    if supported_features & SUPPORT_PREVIOUS_TRACK > 0 {
        media_feats.push(MediaPlayerFeature::Previous);
    }
    if supported_features & SUPPORT_REPEAT_SET > 0 {
        media_feats.push(MediaPlayerFeature::Repeat);
    }
    if supported_features & SUPPORT_SHUFFLE_SET > 0 {
        media_feats.push(MediaPlayerFeature::Shuffle);
    }
    if supported_features & SUPPORT_SELECT_SOUND_MODE > 0 {
        media_feats.push(MediaPlayerFeature::SelectSoundMode);
    }
    if supported_features & SUPPORT_PLAY_MEDIA > 0 {
        media_feats.push(MediaPlayerFeature::PlayMedia);
    }
    if supported_features & SUPPORT_MEDIA_ENQUEUE > 0 {
        media_feats.push(MediaPlayerFeature::PlayMediaAction);
    }
    if supported_features & SUPPORT_BROWSE_MEDIA > 0 {
        media_feats.push(MediaPlayerFeature::BrowseMedia);
    }
    if supported_features & SUPPORT_SEARCH_MEDIA > 0 {
        media_feats.push(MediaPlayerFeature::SearchMedia);
        media_feats.push(MediaPlayerFeature::SearchMediaClasses);
    }
    if supported_features & SUPPORT_CLEAR_PLAYLIST > 0 {
        media_feats.push(MediaPlayerFeature::ClearPlaylist);
    }
    if supported_features & SUPPORT_SEEK > 0 {
        media_feats.push(MediaPlayerFeature::Seek);
    }
    if supported_features & SUPPORT_GROUPING > 0 {
        media_feats.push(MediaPlayerFeature::Grouping);
    }
    media_feats.push(MediaPlayerFeature::MediaDuration);
    media_feats.push(MediaPlayerFeature::MediaPosition);
    media_feats.push(MediaPlayerFeature::MediaTitle);
    media_feats.push(MediaPlayerFeature::MediaArtist);
    media_feats.push(MediaPlayerFeature::MediaAlbum);
    media_feats.push(MediaPlayerFeature::MediaImageUrl);
    media_feats.push(MediaPlayerFeature::MediaType);

    // Note: volume_steps doesn't seem to be retrievable from HA (#14)

    // convert attributes
    let mut attributes = Some(map_media_player_attributes(
        server,
        &entity_id,
        &state,
        Some(ha_attr),
    )?);

    // media classes are not provided from the HA entity
    if media_feats.contains(&MediaPlayerFeature::SearchMediaClasses)
        && let Some(attributes) = attributes.as_mut()
    {
        let classes = vec![
            MediaClass::Album.as_str(),
            MediaClass::App.as_str(),
            MediaClass::Artist.as_str(),
            MediaClass::Channel.as_str(),
            MediaClass::Composer.as_str(),
            MediaClass::Directory.as_str(),
            MediaClass::Episode.as_str(),
            MediaClass::Game.as_str(),
            MediaClass::Genre.as_str(),
            MediaClass::Image.as_str(),
            MediaClass::Movie.as_str(),
            MediaClass::Music.as_str(),
            MediaClass::Playlist.as_str(),
            MediaClass::Podcast.as_str(),
            MediaClass::Season.as_str(),
            MediaClass::Track.as_str(),
            MediaClass::TvShow.as_str(),
            MediaClass::Url.as_str(),
            MediaClass::Video.as_str(),
        ];
        attributes.insert(
            MediaPlayerAttribute::SearchMediaClasses.to_string(),
            classes.into(),
        );
    }

    if media_feats.contains(&MediaPlayerFeature::PlayMediaAction)
        && let Some(attributes) = attributes.as_mut()
    {
        attributes.insert(
            MediaPlayerAttribute::PlayMediaAction.to_string(),
            [
                MediaPlayAction::PlayNow.as_str(),
                MediaPlayAction::PlayNext.as_str(),
                MediaPlayAction::AddToQueue.as_str(),
                "replace",
            ]
            .into(),
        );
    }

    Ok(AvailableIntgEntity {
        entity_id,
        device_id: None, // prepared for device_id handling
        entity_type: EntityType::MediaPlayer,
        device_class,
        name,
        icon: None,
        description: None,
        features: Some(media_feats.into_iter().map(|v| v.to_string()).collect()),
        area: None,
        options: None,
        attributes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use url::Url;

    fn create_test_server() -> Url {
        Url::parse("http://homeassistant.local:8123").unwrap()
    }

    fn ha_player(name: &str, grouping: bool, members: &[&str]) -> Map<String, Value> {
        let features = SUPPORT_PLAY | if grouping { SUPPORT_GROUPING } else { 0 };
        json!({
            "friendly_name": name,
            "supported_features": features,
            "group_members": members
        })
        .as_object()
        .cloned()
        .unwrap()
    }

    /// Sonos players in the living room, kitchen and bedroom, a HEOS player in the office, and a
    /// TV without the grouping feature.
    fn group_players() -> GroupPlayers {
        let mut players = GroupPlayers::default();
        players.set_platforms(HashMap::from([
            ("media_player.living_room".into(), "sonos".into()),
            ("media_player.kitchen".into(), "sonos".into()),
            ("media_player.bedroom".into(), "sonos".into()),
            ("media_player.office".into(), "heos".into()),
            ("media_player.tv".into(), "sonos".into()),
        ]));
        players.update(
            "media_player.living_room",
            Some(&ha_player("Living room", true, &[])),
        );
        players.update(
            "media_player.kitchen",
            Some(&ha_player("Kitchen", true, &[])),
        );
        players.update(
            "media_player.bedroom",
            Some(&ha_player("Bedroom", true, &[])),
        );
        players.update("media_player.office", Some(&ha_player("Office", true, &[])));
        players.update("media_player.tv", Some(&ha_player("TV", false, &[])));
        players
    }

    #[test]
    fn convert_media_player_with_grouping_feature() {
        let mut ha_attr = ha_player("Kitchen", true, &[]);
        let entity = convert_media_player_entity(
            &create_test_server(),
            "media_player.kitchen".into(),
            "idle".into(),
            &mut ha_attr,
        )
        .unwrap();
        let features = entity.features.unwrap();
        assert!(features.contains(&MediaPlayerFeature::Grouping.to_string()));

        let mut ha_attr = ha_player("TV", false, &[]);
        let entity = convert_media_player_entity(
            &create_test_server(),
            "media_player.tv".into(),
            "idle".into(),
            &mut ha_attr,
        )
        .unwrap();
        let features = entity.features.unwrap();
        assert!(!features.contains(&MediaPlayerFeature::Grouping.to_string()));
    }

    #[test]
    fn group_members_are_read_if_home_assistant_reports_them() {
        let mut attr = ha_player(
            "Living room",
            true,
            &["media_player.living_room", "media_player.kitchen"],
        );
        assert_eq!(
            Some(vec![
                "media_player.living_room".to_string(),
                "media_player.kitchen".to_string()
            ]),
            GroupPlayers::ha_group_members(&attr)
        );

        // not grouped: `null` in Home Assistant
        attr.insert("group_members".into(), Value::Null);
        assert_eq!(Some(vec![]), GroupPlayers::ha_group_members(&attr));

        // an unavailable player doesn't have the attribute
        attr.remove("group_members");
        assert_eq!(None, GroupPlayers::ha_group_members(&attr));

        // a group which can't be changed
        let attr = ha_player("Downstairs", false, &["media_player.kitchen"]);
        assert_eq!(
            Some(vec!["media_player.kitchen".to_string()]),
            GroupPlayers::ha_group_members(&attr)
        );
    }

    #[test]
    fn group_attributes_have_names_and_candidates_of_the_same_integration() {
        let mut players = group_players();
        let mut attributes = Map::new();

        players.update(
            "media_player.living_room",
            Some(&ha_player(
                "Living room",
                true,
                &[
                    "media_player.living_room",
                    "media_player.kitchen",
                    "media_player.unknown",
                ],
            )),
        );
        players.apply("media_player.living_room", &mut attributes, false);

        assert_eq!(
            json!({
                "group_members": [
                    { "entity_id": "media_player.living_room", "name": "Living room" },
                    { "entity_id": "media_player.kitchen", "name": "Kitchen" },
                    { "entity_id": "media_player.unknown" }
                ],
                "group_candidates": [
                    { "entity_id": "media_player.bedroom", "name": "Bedroom" },
                    { "entity_id": "media_player.kitchen", "name": "Kitchen" }
                ]
            }),
            Value::Object(attributes)
        );
    }

    #[test]
    fn a_grouped_player_is_always_a_member_of_its_group() {
        let mut players = group_players();
        let mut attributes = Map::new();

        players.update(
            "media_player.kitchen",
            Some(&ha_player("Kitchen", true, &["media_player.living_room"])),
        );
        players.apply("media_player.kitchen", &mut attributes, false);
        assert_eq!(
            json!([
                { "entity_id": "media_player.living_room", "name": "Living room" },
                { "entity_id": "media_player.kitchen", "name": "Kitchen" }
            ]),
            attributes["group_members"]
        );

        // not grouped: an empty list
        players.update(
            "media_player.kitchen",
            Some(&ha_player("Kitchen", true, &[])),
        );
        players.apply("media_player.kitchen", &mut attributes, false);
        assert_eq!(json!([]), attributes["group_members"]);
    }

    #[test]
    fn a_permanent_group_is_not_one_of_its_members_and_not_a_candidate() {
        let mut players = group_players();
        let mut platforms = players.platforms.clone();
        platforms.insert("media_player.downstairs".into(), "sonos".into());
        players.set_platforms(platforms);
        let mut attr = ha_player("Downstairs", true, &["media_player.kitchen"]);
        attr.insert("mass_player_type".into(), "group".into());
        players.update("media_player.downstairs", Some(&attr));

        let mut attributes = Map::new();
        players.apply("media_player.downstairs", &mut attributes, false);
        assert_eq!(
            json!([{ "entity_id": "media_player.kitchen", "name": "Kitchen" }]),
            attributes["group_members"]
        );

        let mut attributes = Map::new();
        players.apply("media_player.kitchen", &mut attributes, false);
        assert_eq!(
            json!([
                { "entity_id": "media_player.bedroom", "name": "Bedroom" },
                { "entity_id": "media_player.living_room", "name": "Living room" }
            ]),
            attributes["group_candidates"]
        );
    }

    #[test]
    fn a_group_which_can_not_be_changed_has_members_and_no_candidates() {
        let mut players = group_players();
        let mut attr = ha_player("Downstairs", false, &["media_player.kitchen"]);
        attr.insert("mass_player_type".into(), "group".into());
        players.update("media_player.downstairs", Some(&attr));

        let mut attributes = Map::new();
        players.apply("media_player.downstairs", &mut attributes, false);

        assert_eq!(
            json!({
                "group_members": [{ "entity_id": "media_player.kitchen", "name": "Kitchen" }]
            }),
            Value::Object(attributes)
        );
    }

    #[test]
    fn an_unavailable_player_keeps_its_group() {
        let mut players = group_players();
        let mut attr = ha_player(
            "Kitchen",
            true,
            &["media_player.kitchen", "media_player.tv"],
        );
        players.update("media_player.kitchen", Some(&attr));
        attr.remove("group_members");
        players.update("media_player.kitchen", Some(&attr));

        assert_eq!(
            ["media_player.kitchen", "media_player.tv"],
            players.members("media_player.kitchen")
        );
    }

    #[test]
    fn group_candidates_are_only_reported_again_in_a_change_event_if_they_changed() {
        let mut players = group_players();

        let mut attributes = Map::new();
        players.apply("media_player.kitchen", &mut attributes, true);
        assert!(attributes.contains_key("group_candidates"));

        let mut attributes = Map::new();
        players.apply("media_player.kitchen", &mut attributes, true);
        assert!(attributes.contains_key("group_members"));
        assert!(!attributes.contains_key("group_candidates"));

        // a player lost the grouping feature
        players.update(
            "media_player.bedroom",
            Some(&ha_player("Bedroom", false, &[])),
        );
        let mut attributes = Map::new();
        players.apply("media_player.kitchen", &mut attributes, true);
        assert_eq!(
            json!([{ "entity_id": "media_player.living_room", "name": "Living room" }]),
            attributes["group_candidates"]
        );

        // always reported with the entity states
        let mut attributes = Map::new();
        players.apply("media_player.kitchen", &mut attributes, false);
        assert!(attributes.contains_key("group_candidates"));
    }

    #[test]
    fn a_player_without_a_known_integration_has_no_group_candidates() {
        let mut players = GroupPlayers::default();
        players.update(
            "media_player.kitchen",
            Some(&ha_player("Kitchen", true, &[])),
        );
        players.update(
            "media_player.bedroom",
            Some(&ha_player("Bedroom", true, &[])),
        );
        let mut attributes = Map::new();

        players.apply("media_player.kitchen", &mut attributes, false);

        assert_eq!(json!([]), attributes["group_candidates"]);
    }

    #[test]
    fn players_removed_from_the_entity_registry_are_forgotten() {
        let mut players = group_players();
        players.set_platforms(HashMap::from([
            ("media_player.living_room".into(), "sonos".into()),
            ("media_player.kitchen".into(), "sonos".into()),
        ]));
        let mut attributes = Map::new();

        players.apply("media_player.kitchen", &mut attributes, false);

        assert_eq!(
            json!([{ "entity_id": "media_player.living_room", "name": "Living room" }]),
            attributes["group_candidates"]
        );
    }

    #[test]
    fn a_group_player_name_is_cut_to_its_maximum_length() {
        let mut players = GroupPlayers::default();
        let name = "ä".repeat(100);
        players.update(
            "media_player.kitchen",
            Some(&ha_player(&name, true, &["media_player.kitchen"])),
        );
        let mut attributes = Map::new();

        players.apply("media_player.kitchen", &mut attributes, false);

        let name = attributes["group_members"][0]["name"].as_str().unwrap();
        assert_eq!(MAX_GROUP_MEMBER_NAME_LEN, name.chars().count());
    }

    #[test]
    fn convert_media_player_basic() {
        let server = create_test_server();
        let entity_id = "media_player.living_room_tv".to_string();
        let state = "playing".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Living Room TV"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(entity_id, entity.entity_id);
        assert_eq!(EntityType::MediaPlayer, entity.entity_type);
        assert_eq!(None, entity.device_class);
        assert_eq!(Some(&"Living Room TV".to_string()), entity.name.get("en"));
        assert!(entity.features.is_some());
        assert!(entity.attributes.is_some());
    }

    #[test]
    fn convert_media_player_no_friendly_name() {
        let server = create_test_server();
        let entity_id = "media_player.bedroom_speaker".to_string();
        let state = "idle".to_string();
        let mut ha_attr = serde_json::from_value(json!({})).unwrap();

        let result = convert_media_player_entity(&server, entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(Some(&entity_id), entity.name.get("en"));
    }

    #[test]
    fn convert_media_player_with_device_class() {
        let server = create_test_server();
        let entity_id = "media_player.spotify".to_string();
        let state = "paused".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Spotify",
            "device_class": "speaker"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(Some("speaker".to_string()), entity.device_class);
    }

    #[test]
    fn convert_media_player_invalid_device_class() {
        let server = create_test_server();
        let entity_id = "media_player.test".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "device_class": "invalid_class"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert_eq!(None, entity.device_class);
    }

    #[test]
    fn convert_media_player_all_features() {
        let server = create_test_server();
        let entity_id = "media_player.full_featured".to_string();
        let state = "playing".to_string();
        let supported_features = SUPPORT_TURN_ON
            | SUPPORT_TURN_OFF
            | SUPPORT_VOLUME_SET
            | SUPPORT_VOLUME_STEP
            | SUPPORT_SELECT_SOURCE
            | SUPPORT_VOLUME_MUTE
            | SUPPORT_PAUSE
            | SUPPORT_PLAY
            | SUPPORT_STOP
            | SUPPORT_NEXT_TRACK
            | SUPPORT_PREVIOUS_TRACK
            | SUPPORT_REPEAT_SET
            | SUPPORT_SHUFFLE_SET
            | SUPPORT_SELECT_SOUND_MODE
            | SUPPORT_SEEK
            | SUPPORT_PLAY_MEDIA
            | SUPPORT_MEDIA_ENQUEUE
            | SUPPORT_CLEAR_PLAYLIST
            | SUPPORT_BROWSE_MEDIA
            | SUPPORT_SEARCH_MEDIA;

        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Full Featured Player",
            "supported_features": supported_features
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Check that all expected features are present
        assert!(features.contains(&MediaPlayerFeature::OnOff.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Volume.to_string()));
        assert!(features.contains(&MediaPlayerFeature::VolumeUpDown.to_string()));
        assert!(features.contains(&MediaPlayerFeature::SelectSource.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Mute.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Unmute.to_string()));
        assert!(features.contains(&MediaPlayerFeature::PlayPause.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Stop.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Next.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Previous.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Repeat.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Shuffle.to_string()));
        assert!(features.contains(&MediaPlayerFeature::SelectSoundMode.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Seek.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaDuration.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaPosition.to_string()));
        assert!(features.contains(&MediaPlayerFeature::PlayMedia.to_string()));
        assert!(features.contains(&MediaPlayerFeature::PlayMediaAction.to_string()));
        assert!(features.contains(&MediaPlayerFeature::ClearPlaylist.to_string()));
        assert!(features.contains(&MediaPlayerFeature::BrowseMedia.to_string()));
        assert!(features.contains(&MediaPlayerFeature::SearchMedia.to_string()));

        // Always present features
        assert!(features.contains(&MediaPlayerFeature::MediaTitle.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaArtist.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaAlbum.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaImageUrl.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaType.to_string()));
    }

    #[test]
    fn convert_media_player_no_features() {
        let server = create_test_server();
        let entity_id = "media_player.basic".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Basic Player",
            "supported_features": 0
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Only the always-present features should be there
        assert_eq!(7, features.len());
        assert!(features.contains(&MediaPlayerFeature::MediaDuration.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaPosition.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaTitle.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaArtist.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaAlbum.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaImageUrl.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaType.to_string()));
    }

    #[test]
    fn convert_media_player_partial_features() {
        let server = create_test_server();
        let entity_id = "media_player.partial".to_string();
        let state = "playing".to_string();
        let supported_features = SUPPORT_VOLUME_SET | SUPPORT_PLAY | SUPPORT_PAUSE;

        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Partial Player",
            "supported_features": supported_features
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&MediaPlayerFeature::Volume.to_string()));
        assert!(features.contains(&MediaPlayerFeature::PlayPause.to_string()));
        assert!(!features.contains(&MediaPlayerFeature::OnOff.to_string()));
        assert!(!features.contains(&MediaPlayerFeature::Stop.to_string()));
    }

    #[test]
    fn convert_media_player_mute_feature() {
        let server = create_test_server();
        let entity_id = "media_player.mute_test".to_string();
        let state = "playing".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_VOLUME_MUTE
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Both mute and unmute should be present
        assert!(features.contains(&MediaPlayerFeature::Mute.to_string()));
        assert!(features.contains(&MediaPlayerFeature::Unmute.to_string()));
    }

    #[test]
    fn convert_media_player_seek_feature() {
        let server = create_test_server();
        let entity_id = "media_player.seek_test".to_string();
        let state = "playing".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_SEEK
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Seek-capable players retain all three features.
        assert!(features.contains(&MediaPlayerFeature::Seek.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaDuration.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaPosition.to_string()));
    }

    #[test]
    fn convert_media_player_progress_without_seek() {
        let server = create_test_server();
        let mut ha_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_PAUSE | SUPPORT_STOP,
            "media_duration": 43.544,
            "media_position": 0.962
        }))
        .unwrap();

        let entity = convert_media_player_entity(
            &server,
            "media_player.no_seek".into(),
            "playing".into(),
            &mut ha_attr,
        )
        .unwrap();
        let features = entity.features.unwrap();
        assert!(features.contains(&MediaPlayerFeature::MediaDuration.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaPosition.to_string()));
        assert!(!features.contains(&MediaPlayerFeature::Seek.to_string()));
    }

    #[test]
    fn idle_player_can_report_progress_on_later_playback() {
        let server = create_test_server();
        let mut idle_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_PAUSE | SUPPORT_STOP
        }))
        .unwrap();
        let entity = convert_media_player_entity(
            &server,
            "media_player.no_seek".into(),
            "idle".into(),
            &mut idle_attr,
        )
        .unwrap();
        let features = entity.features.unwrap();
        assert!(features.contains(&MediaPlayerFeature::MediaDuration.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaPosition.to_string()));
        assert!(!features.contains(&MediaPlayerFeature::Seek.to_string()));
        assert_eq!(
            entity.attributes.unwrap().get("media_duration"),
            Some(&Value::Null)
        );

        let event = EventData {
            entity_id: "media_player.no_seek".into(),
            new_state: serde_json::from_value(json!({
                "state": "playing",
                "attributes": {
                    "media_duration": 43.544,
                    "media_position": 0.962
                }
            }))
            .unwrap(),
        };
        let change = media_player_event_to_entity_change(&server, event).unwrap();
        assert_eq!(
            change.attributes.get("media_duration"),
            Some(&json!(43.544))
        );
        assert_eq!(change.attributes.get("media_position"), Some(&json!(0.962)));
    }

    #[test]
    fn convert_media_player_turn_on_off_combined() {
        let server = create_test_server();
        let entity_id = "media_player.onoff_test".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_TURN_ON | SUPPORT_TURN_OFF
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&MediaPlayerFeature::OnOff.to_string()));
    }

    #[test]
    fn convert_media_player_turn_on_only() {
        let server = create_test_server();
        let entity_id = "media_player.on_only_test".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "supported_features": SUPPORT_TURN_ON
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        assert!(features.contains(&MediaPlayerFeature::OnOff.to_string()));
    }

    #[test]
    fn convert_media_player_with_attributes() {
        let server = create_test_server();
        let entity_id = "media_player.with_attrs".to_string();
        let state = "playing".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Attributes Player",
            "volume_level": 0.5,
            "is_volume_muted": false,
            "media_title": "Test Song",
            "media_artist": "Test Artist"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        assert!(entity.attributes.is_some());

        let attributes = entity.attributes.unwrap();
        assert_eq!(Some(&json!("PLAYING")), attributes.get("state"));
        assert_eq!(Some(&json!(50)), attributes.get("volume"));
        assert_eq!(Some(&json!(false)), attributes.get("muted"));
        assert_eq!(Some(&json!("Test Song")), attributes.get("media_title"));
        assert_eq!(Some(&json!("Test Artist")), attributes.get("media_artist"));
    }

    #[test]
    fn convert_media_player_missing_supported_features() {
        let server = create_test_server();
        let entity_id = "media_player.no_features".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "No Features Player"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Should only have the always-present features
        assert_eq!(7, features.len());
        assert!(!features.contains(&MediaPlayerFeature::Seek.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaTitle.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaArtist.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaAlbum.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaImageUrl.to_string()));
        assert!(features.contains(&MediaPlayerFeature::MediaType.to_string()));
    }

    #[test]
    fn convert_media_player_invalid_supported_features() {
        let server = create_test_server();
        let entity_id = "media_player.invalid_features".to_string();
        let state = "off".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Invalid Features Player",
            "supported_features": "not_a_number"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();
        let features = entity.features.unwrap();

        // Should default to 0 and only have always-present features
        assert_eq!(7, features.len());
    }

    #[test]
    fn convert_media_player_all_states() {
        let server = create_test_server();
        let states = vec![
            "playing",
            "paused",
            "standby",
            "buffering",
            "idle",
            "off",
            "on",
            "unknown",
        ];

        for state in states {
            let entity_id = format!("media_player.state_test_{}", state);
            let mut ha_attr = serde_json::from_value(json!({
                "friendly_name": format!("State Test {}", state)
            }))
            .unwrap();

            let result =
                convert_media_player_entity(&server, entity_id, state.to_string(), &mut ha_attr);

            assert!(result.is_ok(), "Failed for state: {}", state);
            let entity = result.unwrap();
            assert!(entity.attributes.is_some());
        }
    }

    #[test]
    fn convert_media_player_entity_structure() {
        let server = create_test_server();
        let entity_id = "media_player.structure_test".to_string();
        let state = "playing".to_string();
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Structure Test"
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id.clone(), state, &mut ha_attr);

        assert!(result.is_ok(), "Expected converted entity: {result:?}");
        let entity = result.unwrap();

        // Verify required fields
        assert_eq!(entity_id, entity.entity_id);
        assert_eq!(None, entity.device_id);
        assert_eq!(EntityType::MediaPlayer, entity.entity_type);
        assert_eq!(None, entity.area);
        assert_eq!(None, entity.options);
        assert!(entity.name.contains_key("en"));
        assert!(entity.features.is_some());
        assert!(entity.attributes.is_some());
    }

    #[test]
    fn convert_media_player_idle_nullifies_media_attributes() {
        let server = create_test_server();
        let entity_id = "media_player.idle_test".to_string();
        let state = "idle".to_string();

        // Provide minimal HA attributes missing all the media_* fields
        let mut ha_attr = serde_json::from_value(json!({
            "friendly_name": "Idle Player",
            "supported_features": SUPPORT_PLAY
        }))
        .unwrap();

        let result = convert_media_player_entity(&server, entity_id, state, &mut ha_attr);
        assert!(result.is_ok());
        let entity = result.unwrap();
        let attrs = entity.attributes.unwrap();

        // Check that media attributes explicitly become Null to wipe stale UI data
        assert_eq!(Some(&Value::Null), attrs.get("media_title"));
        assert_eq!(Some(&Value::Null), attrs.get("media_duration"));
        assert_eq!(Some(&Value::Null), attrs.get("media_position"));
        assert_eq!(Some(&Value::Null), attrs.get("media_image_url"));
        assert_eq!(Some(&Value::Null), attrs.get("media_type"));
    }
}
