// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Groups of media players: what a player reports of its group, and which services a command for a
//! group calls.
//!
//! Home Assistant reports the members of a group and nothing else. [`Groups`] knows every player whose
//! state the driver gets, whether a Remote uses it or not, and works out the rest. It does no I/O.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use ha_client::EntityState;
use serde_json::{Value, json};
use tokio::time::Instant;
use ucr_integration::entity::{CommandError, GroupMember, MediaPlayerFeature, MediaPlayerUpdate};

use super::{supported_features, text};

/// The integration whose players have a group volume and can take over a playback.
const MUSIC_ASSISTANT: &str = "music_assistant";

const VOLUME_MUTE: u64 = 8;
const VOLUME_STEP: u64 = 1024;
const GROUPING: u64 = 524_288;

/// How long a member may report another level than the one it was given.
const SETTLE: Duration = Duration::from_secs(2);

/// A media player in the entity registry of Home Assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Registered {
    /// Its integration, such as `sonos`.
    pub(crate) integration: String,
    /// The user has hidden it.
    pub(crate) hidden: bool,
}

/// What is known of a player from its last state.
#[derive(Debug, Default)]
struct Player {
    name: Option<String>,
    supported: u64,
    /// It is a group of other players, with a playback of its own.
    permanent: bool,
    /// The members Home Assistant reports. `None` if it never reported any, not even an empty list.
    members: Option<Vec<String>>,
    state: State,
    volume: Option<u8>,
    muted: Option<bool>,
    /// The queue that plays on it.
    queue: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    #[default]
    Unavailable,
    Off,
    Idle,
    /// Paused or buffering.
    Paused,
    Playing,
}

impl State {
    fn read(state: &str) -> Self {
        match state {
            "playing" => Self::Playing,
            "paused" | "buffering" => Self::Paused,
            "on" | "idle" => Self::Idle,
            "off" | "standby" => Self::Off,
            _ => Self::Unavailable,
        }
    }

    fn is_on(self) -> bool {
        !matches!(self, Self::Unavailable | Self::Off)
    }
}

impl Player {
    fn supports(&self, bits: u64) -> bool {
        self.supported & bits != 0
    }
}

/// What a player reports of its group. An attribute the player does not have is `None`.
#[derive(Debug, Default, Clone, PartialEq)]
struct Report {
    members: Option<Vec<GroupMember>>,
    candidates: Option<Vec<GroupMember>>,
    volume: Option<u8>,
    muted: Option<bool>,
    sources: Option<Vec<GroupMember>>,
}

/// A call of a service.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    pub(super) domain: &'static str,
    pub(super) service: &'static str,
    pub(super) entity_id: String,
    pub(super) data: Value,
}

impl Call {
    fn player(service: &'static str, entity_id: &str, data: Value) -> Self {
        Self {
            domain: "media_player",
            service,
            entity_id: entity_id.to_owned(),
            data,
        }
    }

    fn unjoin(entity_id: &str) -> Self {
        Self::player("unjoin", entity_id, Value::Null)
    }
}

/// Calls in the order they are made: those of a step are made at the same time, and the next step
/// waits for their answers.
pub(super) type Steps = Vec<Vec<Call>>;

/// A change of the volume of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    Set(u8),
    Up,
    Down,
}

/// The volume of a group while it is changed.
#[derive(Debug)]
struct Volume {
    /// The levels before the first change. Every change is calculated from them, which keeps the
    /// balance of the members.
    reference: BTreeMap<String, u8>,
    /// The level the group has or gets.
    level: u8,
    /// The last command, or the answer to the last calls.
    changed: Instant,
    /// The presses for the members that can only be stepped, which are not sent yet.
    steps: i32,
    /// Its calls are being made.
    sending: bool,
    /// There was a command since the calls were made.
    waiting: bool,
}

/// Every media player whose state the driver gets.
#[derive(Debug, Default)]
pub(crate) struct Groups {
    players: BTreeMap<String, Player>,
    registry: HashMap<String, Registered>,
    /// What each player has reported last.
    reported: HashMap<String, Report>,
    /// By the leader of the group.
    volumes: HashMap<String, Volume>,
}

impl Groups {
    /// The media players in the entity registry, which has the integration of each. A player that
    /// is not in it any more is gone.
    pub(crate) fn set_registry(&mut self, registry: HashMap<String, Registered>) {
        let before = std::mem::replace(&mut self.registry, registry);
        let gone = before.keys().filter(|id| !self.registry.contains_key(*id));
        let gone: Vec<&String> = gone.collect();
        if !gone.is_empty() {
            self.retain(|id| !gone.iter().any(|gone| *gone == id));
        }
    }

    /// Takes a new state of a media player. Another entity is ignored.
    pub(crate) fn learn(&mut self, entity: &EntityState) {
        let id = &entity.entity_id;
        if !id.starts_with("media_player.") {
            return;
        }
        let given = &entity.attributes;
        let player = self.players.entry(id.clone()).or_default();
        let name = text(given, "friendly_name").filter(|name| !name.is_empty());
        player.name = name.map(str::to_owned);
        player.supported = supported_features(given);
        // An unavailable player has neither of the two: it stays what it was.
        if let Some(kind) = text(given, "mass_player_type") {
            player.permanent = kind == "group";
        }
        if let Some(members) = given.get("group_members") {
            let members = members.as_array().into_iter().flatten();
            let members = members.filter_map(Value::as_str).map(str::to_owned);
            player.members = Some(members.collect());
        }
        player.state = State::read(&entity.state);
        let volume = given.get("volume_level").and_then(Value::as_f64);
        player.volume = volume.map(super::media_player::percent);
        player.muted = given.get("is_volume_muted").and_then(Value::as_bool);
        player.queue = text(given, "active_queue").map(str::to_owned);
    }

    /// Forgets the players that are gone.
    pub(crate) fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.players.retain(|id, _| keep(id));
        self.reported.retain(|id, _| keep(id));
        self.volumes.retain(|id, _| keep(id));
    }

    fn integration(&self, id: &str) -> Option<&str> {
        Some(self.registry.get(id)?.integration.as_str())
    }

    fn is_music_assistant(&self, id: &str) -> bool {
        self.integration(id) == Some(MUSIC_ASSISTANT)
    }

    fn is_permanent(&self, id: &str) -> bool {
        self.players.get(id).is_some_and(|player| player.permanent)
    }

    /// The members Home Assistant reports for this player itself. Empty for a player alone.
    fn own_members(&self, id: &str) -> Vec<String> {
        let Some(player) = self.players.get(id) else {
            return Vec::new();
        };
        let mut members = player.members.clone().unwrap_or_default();
        if player.permanent {
            members.retain(|member| member != id);
        } else if !members.is_empty() && !members.iter().any(|member| member == id) {
            members.push(id.to_owned());
        }
        if members.iter().all(|member| member == id) {
            members.clear();
        }
        members
    }

    /// The members of the group of a player, the leader first. Empty for a player alone.
    fn members(&self, id: &str) -> Vec<String> {
        let own = self.own_members(id);
        if !own.is_empty() || self.is_permanent(id) {
            return own;
        }
        // Some integrations report the group for the leader only.
        let others = self.players.iter().filter(|(_, player)| !player.permanent);
        others
            .map(|(other, _)| self.own_members(other))
            .find(|members| members.iter().any(|member| member == id))
            .unwrap_or_default()
    }

    /// The player that takes the changes of the group: the leader, a permanent group itself, or a
    /// player alone.
    fn leader(&self, id: &str) -> String {
        if self.is_permanent(id) {
            return id.to_owned();
        }
        let first = self.members(id).into_iter().next();
        first.unwrap_or_else(|| id.to_owned())
    }

    fn is_follower(&self, id: &str) -> bool {
        self.leader(id) != id
    }

    fn member(&self, id: &str) -> GroupMember {
        let member = GroupMember::new(id);
        match self.players.get(id).and_then(|player| player.name.as_ref()) {
            Some(name) => member.with_name(name),
            None => member,
        }
    }

    fn by_name(&self, mut ids: Vec<&String>) -> Vec<String> {
        ids.sort_by_cached_key(|id| {
            let name = self.players.get(*id).and_then(|p| p.name.as_ref());
            (name.unwrap_or(id).to_lowercase(), (*id).clone())
        });
        ids.into_iter().cloned().collect()
    }

    /// The features for groups.
    pub(super) fn features(&self, id: &str) -> Vec<MediaPlayerFeature> {
        let Some(player) = self.players.get(id) else {
            return Vec::new();
        };
        let mut features = Vec::new();
        if player.supports(GROUPING) {
            features.push(MediaPlayerFeature::Grouping);
            if self.has_group_volume(id) {
                features.extend([
                    MediaPlayerFeature::GroupVolume,
                    MediaPlayerFeature::GroupMute,
                ]);
            }
        }
        if self.is_music_assistant(id) {
            features.push(MediaPlayerFeature::TransferPlayback);
        }
        features
    }

    /// A permanent group has the volume of the group as its own.
    fn has_group_volume(&self, id: &str) -> bool {
        let player = self.players.get(id);
        player.is_some_and(|player| player.supports(GROUPING) && !player.permanent)
            && self.is_music_assistant(id)
    }

    /// The players that can be added to the group. Home Assistant does not say which fit together.
    fn candidates(&self, id: &str) -> Vec<String> {
        let Some(integration) = self.integration(id) else {
            return Vec::new();
        };
        let fits = |other: &str, player: &Player| {
            let entry = self.registry.get(other);
            other != id
                && player.supports(GROUPING)
                && !player.permanent
                && player.state != State::Unavailable
                && entry.is_some_and(|entry| entry.integration == integration && !entry.hidden)
        };
        let players = self.players.iter();
        let fitting = players.filter(|(other, player)| fits(other, player));
        self.by_name(fitting.map(|(other, _)| other).collect())
    }

    /// The players whose playback can be moved to this one: those with a playback of their own.
    fn sources(&self, id: &str) -> Vec<String> {
        let permanent = self.players.iter().filter(|(_, player)| player.permanent);
        let queues_of_groups: BTreeSet<&String> = permanent
            .filter_map(|(_, player)| player.queue.as_ref())
            .collect();
        let has_playback = |other: &str, player: &Player| {
            let Some(queue) = &player.queue else {
                return false;
            };
            // A speaker of a permanent group plays the queue of the group.
            other != id
                && matches!(player.state, State::Playing | State::Paused)
                && self.is_music_assistant(other)
                && !self.is_follower(other)
                && (player.permanent || !queues_of_groups.contains(queue))
        };
        let players = self.players.iter();
        let playing = players.filter(|(other, player)| has_playback(other, player));
        self.by_name(playing.map(|(other, _)| other).collect())
    }

    /// The players the volume of a group is made of: the members that are on, or the player itself.
    fn sounding(&self, id: &str) -> Vec<(&String, &Player)> {
        let members = self.members(id);
        let players = self.players.iter();
        if members.is_empty() {
            return players.filter(|(other, _)| *other == id).collect();
        }
        players
            .filter(|(other, player)| members.contains(other) && player.state.is_on())
            .collect()
    }

    fn levels(&self, id: &str) -> BTreeMap<String, u8> {
        let sounding = self.sounding(id).into_iter();
        sounding
            .filter_map(|(member, player)| Some((member.clone(), player.volume?)))
            .collect()
    }

    /// Whether all members that report a mute state are muted. `None` if none does.
    fn muted(&self, id: &str) -> Option<bool> {
        let sounding = self.sounding(id).into_iter();
        let states: Vec<bool> = sounding.filter_map(|(_, player)| player.muted).collect();
        (!states.is_empty()).then(|| states.iter().all(|muted| *muted))
    }

    fn report(&self, id: &str) -> Report {
        let Some(player) = self.players.get(id) else {
            return Report::default();
        };
        let list = |ids: Vec<String>| ids.iter().map(|id| self.member(id)).collect();
        let grouping = player.supports(GROUPING);
        let members = self.members(id);
        let has_members = grouping || player.members.is_some() || !members.is_empty();
        let volume = self.has_group_volume(id);
        Report {
            members: has_members.then(|| list(members)),
            candidates: grouping.then(|| list(self.candidates(id))),
            volume: volume
                .then(|| self.levels(id).into_values().max())
                .flatten(),
            muted: volume.then(|| self.muted(id)).flatten(),
            sources: self.is_music_assistant(id).then(|| list(self.sources(id))),
        }
    }

    /// Adds the attributes for groups to those of a player.
    pub(super) fn attributes(&mut self, id: &str, update: MediaPlayerUpdate) -> MediaPlayerUpdate {
        let report = self.report(id);
        self.reported.insert(id.to_owned(), report.clone());
        report.add_to(update)
    }

    /// What has changed for the players a Remote was offered, since it was reported.
    pub(super) fn changes(&mut self) -> Vec<(String, MediaPlayerUpdate)> {
        let known: Vec<String> = self.reported.keys().cloned().collect();
        let mut changes = Vec::new();
        for id in known {
            let now = self.report(&id);
            let Some(before) = self.reported.get_mut(&id).filter(|before| **before != now) else {
                continue;
            };
            changes.push((id, now.without(before).add_to(MediaPlayerUpdate::new())));
            *before = now;
        }
        changes
    }

    /// The players to follow for those the Remotes use: the others of the same integrations, sorted.
    pub(crate) fn others(&self, used: &[String]) -> Vec<String> {
        let integrations: BTreeSet<&str> = used
            .iter()
            .filter(|id| {
                let player = self.players.get(*id);
                player.is_some_and(|player| player.supports(GROUPING))
                    || self.is_music_assistant(id)
            })
            .filter_map(|id| self.integration(id))
            .collect();
        let entries = self.registry.iter();
        let others: BTreeSet<&String> = entries
            .filter(|(_, entry)| integrations.contains(entry.integration.as_str()))
            .map(|(id, _)| id)
            .filter(|id| !used.contains(id))
            .collect();
        others.into_iter().cloned().collect()
    }

    /// The players whose groups are changed one command at a time.
    pub(super) fn system(&self, id: &str) -> String {
        self.integration(id).unwrap_or_default().to_owned()
    }

    fn check_member(&self, target: &str, id: &str) -> Result<(), CommandError> {
        if !self.players.contains_key(id) && !self.registry.contains_key(id) {
            return Err(CommandError::NotFound(format!("media player {id}")));
        }
        match (self.integration(target), self.integration(id)) {
            (Some(one), Some(other)) if one != other => Err(CommandError::BadRequest(format!(
                "{id} is a player of another integration"
            ))),
            _ => Ok(()),
        }
    }

    fn check_grouping(&self, id: &str, command: &str) -> Result<(), CommandError> {
        let player = self.players.get(id);
        if player.is_some_and(|player| player.supports(GROUPING)) {
            Ok(())
        } else {
            Err(CommandError::NotImplemented(command.to_owned()))
        }
    }

    fn join_call(leader: &str, players: &[&String]) -> Call {
        Call::player("join", leader, json!({"group_members": players}))
    }

    /// Adds players to the group of this one.
    pub(super) fn join(&self, id: &str, players: &[String]) -> Result<Steps, CommandError> {
        self.check_grouping(id, "join")?;
        for player in players {
            self.check_member(id, player)?;
        }
        let members = self.members(id);
        let missing: Vec<&String> = players
            .iter()
            .filter(|player| *player != id && !members.contains(player))
            .collect();
        if missing.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![vec![Self::join_call(&self.leader(id), &missing)]])
    }

    /// The player leaves its group. A permanent group ends its playback.
    pub(super) fn unjoin(&self, id: &str) -> Result<Steps, CommandError> {
        self.check_grouping(id, "unjoin")?;
        if self.members(id).is_empty() && !self.is_permanent(id) {
            return Ok(Vec::new());
        }
        Ok(vec![vec![Call::unjoin(id)]])
    }

    /// Removes players from the group of this one, and from no other.
    pub(super) fn remove(&self, id: &str, players: &[String]) -> Result<Steps, CommandError> {
        self.check_grouping(id, "unjoin")?;
        for player in players {
            self.check_member(id, player)?;
        }
        let members = self.members(id);
        let removed: Vec<&String> = members.iter().filter(|m| players.contains(m)).collect();
        Ok(self.removal(id, &removed))
    }

    /// The leader goes last, so that the group ends or gets another one only then.
    fn removal(&self, id: &str, removed: &[&String]) -> Steps {
        let leader = self.leader(id);
        let (last, first): (Vec<&String>, Vec<&String>) =
            removed.iter().partition(|member| **member == &leader);
        [first, last]
            .into_iter()
            .filter(|step| !step.is_empty())
            .map(|step| step.into_iter().map(|id| Call::unjoin(id)).collect())
            .collect()
    }

    /// Makes the group consist of this player and these. For a permanent group they are its speakers.
    pub(super) fn set(&self, id: &str, players: &[String]) -> Result<Steps, CommandError> {
        self.check_grouping(id, "set_group")?;
        for player in players {
            self.check_member(id, player)?;
        }
        let members = self.members(id);
        let alone = !players.iter().any(|player| player != id);
        if alone && self.is_follower(id) {
            // The others stay together.
            return Ok(vec![vec![Call::unjoin(id)]]);
        }
        let missing: Vec<&String> = players
            .iter()
            .filter(|player| *player != id && !members.contains(player))
            .collect();
        let surplus: Vec<&String> = members
            .iter()
            .filter(|member| *member != id && !players.contains(member))
            .collect();
        let mut steps = Vec::new();
        // Before the others leave: the group never ends in between, and still has its leader.
        if !missing.is_empty() {
            steps.push(vec![Self::join_call(&self.leader(id), &missing)]);
        }
        steps.extend(self.removal(id, &surplus));
        Ok(steps)
    }

    /// Moves the playback of another player to this one. Without a source, of one that plays.
    pub(super) fn transfer(&self, id: &str, source: Option<&str>) -> Result<Steps, CommandError> {
        if !self.is_music_assistant(id) {
            return Err(CommandError::NotImplemented("transfer_playback".to_owned()));
        }
        let source = match source {
            Some(source) if source == id => {
                let own = "the player is the source itself";
                return Err(CommandError::BadRequest(own.to_owned()));
            }
            Some(source) => {
                self.check_member(id, source)?;
                self.leader(source)
            }
            None => {
                let plays = |id: &String| {
                    let player = self.players.get(id);
                    player.is_some_and(|player| player.state == State::Playing)
                };
                let nothing = || CommandError::BadRequest("no other player is playing".to_owned());
                let mut sources = self.sources(id).into_iter();
                sources.find(plays).ok_or_else(nothing)?
            }
        };
        if source == id {
            // A follower of this player: it plays already what it should.
            return Ok(Vec::new());
        }
        Ok(vec![vec![Call {
            domain: MUSIC_ASSISTANT,
            service: "transfer_queue",
            entity_id: id.to_owned(),
            data: json!({"source_player": source}),
        }]])
    }

    /// Mutes the group or unmutes it. `None` changes its state.
    pub(super) fn mute(&self, id: &str, mute: Option<bool>) -> Result<Steps, CommandError> {
        if !self.has_group_volume(id) {
            return Err(CommandError::NotImplemented("group_mute".to_owned()));
        }
        let mute = mute.unwrap_or_else(|| self.muted(id) != Some(true));
        let sounding = self.sounding(id).into_iter();
        let calls: Vec<Call> = sounding
            .filter(|(_, player)| player.supports(VOLUME_MUTE))
            .map(|(id, _)| Call::player("volume_mute", id, json!({"is_volume_muted": mute})))
            .collect();
        if calls.is_empty() {
            let cannot = "no player of the group can be muted";
            return Err(CommandError::BadRequest(cannot.to_owned()));
        }
        Ok(vec![calls])
    }

    /// Changes the volume of the group. Returns the group whose calls have to be made now, with
    /// [`volume_calls`](Self::volume_calls). `None` while others are on their way: they are followed by
    /// those for this change.
    pub(super) fn change_volume(
        &mut self,
        id: &str,
        change: Level,
        now: Instant,
    ) -> Result<Option<String>, CommandError> {
        if !self.has_group_volume(id) {
            return Err(CommandError::NotImplemented("group_volume".to_owned()));
        }
        let levels = self.levels(id);
        let steppers = !self.steppers(id).is_empty();
        if levels.is_empty() && (matches!(change, Level::Set(_)) || !steppers) {
            let none = "no player of the group has a volume";
            return Err(CommandError::BadRequest(none.to_owned()));
        }
        let leader = self.leader(id);
        let loudest = levels.values().copied().max().unwrap_or_default();
        let known = self.volumes.get(&leader);
        let kept = known.is_some_and(|volume| volume.holds(&levels, now));
        let sending = known.is_some_and(|volume| volume.sending);
        if !kept {
            let volume = Volume {
                reference: levels,
                level: loudest,
                changed: now,
                steps: 0,
                sending,
                waiting: false,
            };
            self.volumes.insert(leader.clone(), volume);
        }
        let volume = self.volumes.get_mut(&leader);
        let volume = volume.expect("it was there, or was added");
        volume.changed = now;
        match change {
            Level::Set(level) => volume.level = level.min(100),
            Level::Up => {
                volume.level = (volume.level + step(volume.level)).min(100);
                volume.steps += 1;
            }
            Level::Down => {
                volume.level = volume.level.saturating_sub(step(volume.level));
                volume.steps -= 1;
            }
        }
        if volume.sending {
            volume.waiting = true;
            return Ok(None);
        }
        volume.sending = true;
        Ok(Some(leader))
    }

    /// The members that are on and can only be stepped.
    fn steppers(&self, id: &str) -> Vec<String> {
        let sounding = self.sounding(id).into_iter();
        sounding
            .filter(|(_, player)| player.volume.is_none() && player.supports(VOLUME_STEP))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The calls for the volume the group should have now.
    pub(super) fn volume_calls(&mut self, leader: &str) -> Vec<Call> {
        let steppers = self.steppers(leader);
        let Some(volume) = self.volumes.get_mut(leader) else {
            return Vec::new();
        };
        volume.waiting = false;
        let steps = std::mem::take(&mut volume.steps);
        let service = match steps {
            0 => None,
            1.. => Some("volume_up"),
            _ => Some("volume_down"),
        };
        let levels = volume.wanted().into_iter().map(|(id, level)| {
            let level = f64::from(level) / 100.0;
            Call::player("volume_set", &id, json!({"volume_level": level}))
        });
        let stepped = service.into_iter().flat_map(|service| {
            let steppers = steppers.iter();
            steppers.map(move |id| Call::player(service, id, Value::Null))
        });
        levels.chain(stepped).collect()
    }

    /// The calls were answered. Says whether the volume was changed meanwhile, and has to be sent again.
    pub(super) fn volume_sent(&mut self, leader: &str, now: Instant) -> bool {
        let Some(volume) = self.volumes.get_mut(leader) else {
            return false;
        };
        volume.changed = now;
        volume.sending = volume.waiting;
        volume.waiting
    }

    /// A player gets a volume of its own, which is the new balance of its group.
    pub(super) fn forget_volume(&mut self, id: &str) {
        let leader = self.leader(id);
        if let Some(volume) = self.volumes.get_mut(&leader) {
            volume.reference.clear();
        }
    }
}

impl Volume {
    /// The level of each member: in proportion towards 100 above the reference, and towards 0 below.
    fn wanted(&self) -> BTreeMap<String, u8> {
        let base = f64::from(self.reference.values().copied().max().unwrap_or_default());
        let level = f64::from(self.level);
        let wanted = |own: u8| {
            let own = f64::from(own);
            let wanted = if level >= base {
                if base >= 100.0 {
                    own
                } else {
                    own + (100.0 - own) * (level - base) / (100.0 - base)
                }
            } else {
                own * level / base
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let wanted = wanted.round().clamp(0.0, 100.0) as u8;
            wanted
        };
        let members = self.reference.iter();
        members
            .map(|(id, own)| (id.clone(), wanted(*own)))
            .collect()
    }

    /// Whether the balance is still the one of the reference: the same members, with the levels they
    /// were given. A member may be late, or round its level.
    fn holds(&self, levels: &BTreeMap<String, u8>, now: Instant) -> bool {
        if !self.reference.keys().eq(levels.keys()) {
            return false;
        }
        let settling = self.sending || now.saturating_duration_since(self.changed) < SETTLE;
        settling
            || self
                .wanted()
                .iter()
                .all(|(id, wanted)| levels[id].abs_diff(*wanted) <= 1)
    }
}

/// One press of a volume key: finer near both ends.
fn step(level: u8) -> u8 {
    match level {
        0..10 | 91.. => 1,
        10..30 | 71..=90 => 2,
        30..=70 => 3,
    }
}

impl Report {
    /// The attributes that are not the same as before.
    fn without(&self, before: &Self) -> Self {
        fn changed<T: Clone + PartialEq>(now: &Option<T>, before: &Option<T>) -> Option<T> {
            now.clone().filter(|_| now != before)
        }
        Self {
            members: changed(&self.members, &before.members),
            candidates: changed(&self.candidates, &before.candidates),
            volume: changed(&self.volume, &before.volume),
            muted: changed(&self.muted, &before.muted),
            sources: changed(&self.sources, &before.sources),
        }
    }

    fn add_to(self, mut update: MediaPlayerUpdate) -> MediaPlayerUpdate {
        if let Some(members) = self.members {
            update = update.group_members(members);
        }
        if let Some(candidates) = self.candidates {
            update = update.group_candidates(candidates);
        }
        if let Some(volume) = self.volume {
            update = update.group_volume(volume);
        }
        if let Some(muted) = self.muted {
            update = update.group_muted(muted);
        }
        if let Some(sources) = self.sources {
            update = update.transfer_sources(sources);
        }
        update
    }
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
