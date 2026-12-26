// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Media players that can be grouped: what the services for groups and volumes do with them. Every
//! member reports the whole group, the leader first, as the players of Music Assistant do.

use serde_json::{Value, json};

use crate::FakeHa;
use crate::schema::texts;
use crate::server::State;

impl FakeHa {
    /// Lets the services `join`, `unjoin`, `volume_set` and `volume_mute` of the media players, and
    /// `transfer_queue` of Music Assistant, change the players. Without it a call changes nothing.
    pub fn simulate_players(&self) {
        self.state().simulates_players = true;
    }
}

impl State {
    pub(crate) fn play(&mut self, (domain, service): &(String, String), message: &Value) {
        let data = &message["service_data"];
        for player in texts(&message["target"]["entity_id"]) {
            match (domain.as_str(), service.as_str()) {
                ("media_player", "join") => self.join(&player, &texts(&data["group_members"])),
                ("media_player", "unjoin") => self.leave(&player),
                ("media_player", "volume_set") => {
                    self.set_attribute(&player, "volume_level", data["volume_level"].clone());
                }
                ("media_player", "volume_mute") => {
                    let muted = data["is_volume_muted"].clone();
                    self.set_attribute(&player, "is_volume_muted", muted);
                }
                ("music_assistant", "transfer_queue") => {
                    if let Some(source) = data["source_player"].as_str() {
                        self.transfer(source, &player);
                    }
                }
                _ => {}
            }
        }
    }

    fn set_attribute(&mut self, player: &str, name: &str, value: Value) {
        let Some(state) = self.entities.get(player).cloned() else {
            return;
        };
        let mut attributes = state["attributes"].clone();
        attributes[name] = value;
        let state = state["state"].as_str().unwrap_or_default();
        self.change(player, Some((state, attributes)));
    }

    fn group(&self, player: &str) -> Vec<String> {
        let state = self.entities.get(player);
        state.map_or_else(Vec::new, |state| {
            texts(&state["attributes"]["group_members"])
        })
    }

    fn set_group(&mut self, members: &[String]) {
        let group = if members.len() > 1 { members } else { &[] };
        for member in members {
            self.set_attribute(member, "group_members", json!(group));
        }
    }

    fn join(&mut self, leader: &str, players: &[String]) {
        for player in players {
            self.leave(player);
        }
        let mut group = self.group(leader);
        if group.is_empty() {
            group.push(leader.to_owned());
        }
        group.extend(players.iter().cloned());
        self.set_group(&group);
    }

    /// When the leader leaves, the next member leads the others.
    fn leave(&mut self, player: &str) {
        let mut group = self.group(player);
        group.retain(|member| member != player);
        self.set_attribute(player, "group_members", json!([]));
        self.set_group(&group);
    }

    fn transfer(&mut self, source: &str, target: &str) {
        if self
            .group(target)
            .first()
            .is_some_and(|leader| leader != target)
        {
            self.leave(target);
        }
        let Some(from) = self.entities.get(source).cloned() else {
            return;
        };
        let state = from["state"].as_str().unwrap_or_default().to_owned();
        let attributes = |state: &mut Self, player: &str, queue: Value| {
            let known = state.entities.get(player);
            let mut attributes = known.map_or(json!({}), |known| known["attributes"].clone());
            attributes["active_queue"] = queue;
            attributes
        };
        let stopped = attributes(self, source, Value::Null);
        self.change(source, Some(("idle", stopped)));
        let playing = attributes(self, target, target.into());
        self.change(target, Some((&state, playing)));
    }
}
