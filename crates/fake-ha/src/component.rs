// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The messages of the Unfolded Circle component for Home Assistant.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::FakeHa;
use crate::entities::Subscription;
use crate::schema::{Kind, check, texts};
use crate::server::State;

/// The messages of the component.
pub(crate) const MESSAGES: &[&str] = &[
    "unfoldedcircle/entities/states",
    "unfoldedcircle/event/configure/subscribe",
    "unfoldedcircle/event/configure/unsubscribe",
    "unfoldedcircle/event/entities/subscribe",
    "unfoldedcircle/event/entities/unsubscribe",
    "unfoldedcircle/info",
];

/// The component.
#[derive(Debug, Default)]
pub(crate) struct Component {
    pub(crate) installed: bool,
    /// The Remotes set up in Home Assistant by their name, with the entities chosen for them.
    remotes: BTreeMap<String, Vec<String>>,
}

impl Component {
    /// Adds the entities a Remote uses to those chosen for it, and returns the chosen ones. A
    /// Remote that is not set up in Home Assistant has none.
    fn add_used(&mut self, client_id: &str, used: &[String]) -> Vec<String> {
        let Some(chosen) = self.remotes.get_mut(client_id) else {
            return Vec::new();
        };
        for entity in used {
            if !chosen.contains(entity) {
                chosen.push(entity.clone());
            }
        }
        chosen.clone()
    }
}

/// What a test does with the component.
impl FakeHa {
    /// Makes the messages of the component known, also on open connections, or unknown again.
    pub fn set_component(&self, installed: bool) {
        let mut state = self.state();
        state.component.installed = installed;
        if !installed {
            state.keep_subscriptions(|s| {
                matches!(
                    s,
                    Subscription::Events(_) | Subscription::Short(_) | Subscription::Run
                )
            });
        }
    }

    /// Tells the subscribed clients that Home Assistant has loaded this component, by its domain
    /// such as `unfoldedcircle`. It does not make messages known: Home Assistant sends the event
    /// also when the component could not be set up.
    pub fn load_component(&self, domain: &str) {
        let data = json!({"component": domain});
        self.state().fire("component_loaded", &data);
    }

    /// Sets a Remote up in Home Assistant, by the name it sends as `client_id`, with the entities
    /// chosen for it. Sends nothing.
    pub fn add_remote(&self, client_id: &str, entities: &[&str]) {
        let entities = entities.iter().map(|&entity| entity.to_owned()).collect();
        self.state()
            .component
            .remotes
            .insert(client_id.to_owned(), entities);
    }

    /// The entities chosen for a Remote, with those it has used since. `None` for a Remote that is
    /// not set up.
    pub fn chosen_entities(&self, client_id: &str) -> Option<Vec<String>> {
        self.state().component.remotes.get(client_id).cloned()
    }

    /// Chooses the entities of a Remote, as a user does in Home Assistant: the Remote gets the
    /// event with their states, if it has subscribed.
    pub fn choose_entities(&self, client_id: &str, entities: &[&str]) {
        self.add_remote(client_id, entities);
        let state = self.state();
        let states: Vec<&Value> = entities
            .iter()
            .filter_map(|entity| state.entities.get(entity))
            .collect();
        // The component tells the first subscription it finds for the name.
        let subscribed = state.subscriptions().find(
            |(_, _, subscription)| matches!(subscription, Subscription::Choice(name) if name == client_id),
        );
        if let Some((connection, id, _)) = subscribed {
            state.event(connection, id, &json!({"data": states}));
        }
    }
}

impl State {
    pub(crate) fn component_message(
        &mut self,
        connection: usize,
        id: u64,
        kind: &str,
        message: &Value,
    ) -> Result<(), String> {
        let action = kind.trim_start_matches("unfoldedcircle/");
        match action {
            "info" | "entities/states" => {
                check(
                    message,
                    &[],
                    &[("message", Kind::Text), ("data", Kind::Object)],
                )?;
            }
            _ => check(message, &[], &[("data", Kind::Object)])?,
        }
        let data = &message["data"];
        let client_id = data["client_id"].as_str().unwrap_or("").to_owned();
        match action {
            "info" => {
                let mut data = data.as_object().cloned().unwrap_or_default();
                data.insert("version".into(), "1.1".into());
                let answer = json!({
                    "id": id,
                    "type": "result",
                    "success": true,
                    "result": {"state": "CONNECTED", "cat": "DEVICE", "version": "1.0.0"},
                    "message": message.get("message"),
                    "data": data,
                });
                self.send(connection, &answer);
            }
            "entities/states" => {
                let states = self.states_for(&client_id, texts(&data["entity_ids"]));
                self.result(connection, id, &states.into());
            }
            "event/configure/unsubscribe" | "event/entities/unsubscribe" => {
                self.unsubscribe(connection, data["subscription_id"].as_u64().unwrap_or(0));
                self.result(connection, id, &Value::Null);
            }
            // The component fails without the data.
            _ if data.is_null() => self.error(connection, id, "unknown_error", "Unknown error"),
            "event/configure/subscribe" => {
                self.subscribe(connection, id, Subscription::Choice(client_id));
                self.result(connection, id, &Value::Null);
            }
            _ => {
                let entities = texts(&data["entities"]);
                self.component.add_used(&client_id, &entities);
                self.subscribe(connection, id, Subscription::Entities(entities.clone()));
                self.result(connection, id, &Value::Null);
                // A Remote that slept has missed changes of its media players.
                let players = entities.iter().filter(|e| e.starts_with("media_player."));
                for state in players.filter_map(|player| self.entities.get(player)) {
                    let entity = &state["entity_id"];
                    let data = json!({"entity_id": entity, "new_state": state, "old_state": null});
                    self.event(connection, id, &json!({"data": data}));
                }
            }
        }
        Ok(())
    }

    fn states_for(&mut self, client_id: &str, mut wanted: Vec<String>) -> Vec<Value> {
        if wanted.is_empty() {
            return self.entities.all();
        }
        for entity in self.component.add_used(client_id, &wanted) {
            if !wanted.contains(&entity) {
                wanted.push(entity);
            }
        }
        let states = wanted.iter().filter_map(|entity| self.entities.get(entity));
        states.cloned().collect()
    }
}
