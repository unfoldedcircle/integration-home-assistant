// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Entities: their states, the events of a change, and service calls.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use time::format_description::StaticFormatDescription;
use time::macros::format_description;
use time::{Duration, OffsetDateTime};

use crate::FakeHa;
use crate::schema::{Kind, check};
use crate::server::State;

/// The messages this module answers.
pub(crate) const MESSAGES: &[&str] = &[
    "call_service",
    "get_states",
    "subscribe_events",
    "unsubscribe_events",
];

/// The form of a time in Home Assistant, which is always in UTC.
const TIME: StaticFormatDescription =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:6]+00:00");

/// The user the token belongs to.
const USER: &str = "0123456789abcdef0123456789abcdef";

/// What a client has subscribed to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Subscription {
    /// `subscribe_events`, for one type of event or for all.
    Events(Option<String>),
    /// The component: changes of these entities.
    Entities(Vec<String>),
    /// The component: the entities a user chooses for this Remote.
    Choice(String),
    /// A voice run. It ends with its subscription.
    Run,
}

/// The entities.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    states: BTreeMap<String, Value>,
    /// Services a call is refused for.
    missing_services: BTreeSet<(String, String)>,
    clock_offset: Duration,
    contexts: u64,
}

impl Entities {
    pub(crate) fn get(&self, entity_id: &str) -> Option<&Value> {
        self.states.get(entity_id)
    }

    pub(crate) fn all(&self) -> Vec<Value> {
        self.states.values().cloned().collect()
    }

    /// The time of the server, in the form of Home Assistant.
    pub(crate) fn now(&self) -> String {
        let now = OffsetDateTime::now_utc() + self.clock_offset;
        now.format(TIME)
            .expect("a time has every part of the format")
    }

    pub(crate) fn context(&mut self) -> Value {
        self.contexts += 1;
        let id = format!("01FAKE{:020}", self.contexts);
        json!({"id": id, "parent_id": null, "user_id": null})
    }
}

/// What a test does with the entities.
impl FakeHa {
    /// Adds an entity or changes it. A subscribed client gets the event, unless nothing changed.
    pub fn set_state(&self, entity_id: &str, state: &str, attributes: Value) {
        self.state().change(entity_id, Some((state, attributes)));
    }

    /// Removes an entity. A subscribed client gets an event without a new state.
    pub fn remove_state(&self, entity_id: &str) {
        self.state().change(entity_id, None);
    }

    /// Moves the clock of the server this many seconds ahead of the one of this computer, or
    /// behind it.
    pub fn set_clock_offset(&self, seconds: i64) {
        self.state().entities.clock_offset = Duration::seconds(seconds);
    }

    /// Refuses calls of this service as one that does not exist. Every other service exists.
    pub fn remove_service(&self, domain: &str, service: &str) {
        let service = (domain.to_owned(), service.to_owned());
        self.state().entities.missing_services.insert(service);
    }
}

fn event(event_type: &str, data: &Value, now: &str, context: &Value) -> Value {
    json!({
        "event_type": event_type,
        "data": data,
        "origin": "LOCAL",
        "time_fired": now,
        "context": context,
    })
}

impl State {
    fn change(&mut self, entity_id: &str, new: Option<(&str, Value)>) {
        let old = self.entities.get(entity_id).cloned();
        let now = self.entities.now();
        let context = self.entities.context();
        let new = match new {
            None => {
                if self.entities.states.remove(entity_id).is_none() {
                    return;
                }
                Value::Null
            }
            Some((state, attributes)) => {
                let same_state = old.as_ref().filter(|old| old["state"] == state);
                let changed = same_state.map_or(json!(now), |old| old["last_changed"].clone());
                if let Some(old) = same_state.filter(|old| old["attributes"] == attributes) {
                    let mut reported = old.clone();
                    reported["last_reported"] = now.into();
                    self.entities.states.insert(entity_id.to_owned(), reported);
                    return;
                }
                let new = json!({
                    "entity_id": entity_id,
                    "state": state,
                    "attributes": attributes,
                    "last_changed": changed,
                    "last_reported": now,
                    "last_updated": now,
                    "context": context,
                });
                self.entities
                    .states
                    .insert(entity_id.to_owned(), new.clone());
                new
            }
        };
        let data = json!({"entity_id": entity_id, "old_state": old, "new_state": new});
        let event = event("state_changed", &data, &now, &context);
        for (connection, id, subscription) in self.subscriptions() {
            match subscription {
                Subscription::Events(kind) => {
                    self.fired(connection, id, kind.as_deref(), &event);
                }
                // The component sends nothing but the data.
                Subscription::Entities(entities) if entities.iter().any(|e| e == entity_id) => {
                    self.event(connection, id, &json!({"data": data}));
                }
                _ => {}
            }
        }
    }

    /// Sends an event of Home Assistant to the clients that subscribed to it.
    pub(crate) fn fire(&mut self, event_type: &str, data: &Value) {
        let now = self.entities.now();
        let context = self.entities.context();
        let event = event(event_type, data, &now, &context);
        for (connection, id, subscription) in self.subscriptions() {
            if let Subscription::Events(kind) = subscription {
                self.fired(connection, id, kind.as_deref(), &event);
            }
        }
    }

    /// Sends the event if the subscription is for its type, or for all.
    fn fired(&self, connection: usize, id: u64, wanted: Option<&str>, event: &Value) {
        if wanted.is_none_or(|wanted| event["event_type"] == wanted) {
            self.event(connection, id, event);
        }
    }

    pub(crate) fn entity_message(
        &mut self,
        connection: usize,
        id: u64,
        kind: &str,
        message: &Value,
    ) -> Result<(), String> {
        match kind {
            "get_states" => {
                check(message, &[], &[])?;
                self.result(connection, id, &self.entities.all().into());
            }
            "subscribe_events" => {
                check(message, &[], &[("event_type", Kind::Text)])?;
                let event_type = message["event_type"].as_str();
                // The event type `*` is the default and stands for all.
                let event_type = event_type.filter(|kind| *kind != "*").map(str::to_owned);
                self.subscribe(connection, id, Subscription::Events(event_type));
                self.result(connection, id, &Value::Null);
            }
            "unsubscribe_events" => {
                check(message, &[("subscription", Kind::Whole)], &[])?;
                let subscription = message["subscription"].as_u64().unwrap_or(0);
                match self.unsubscribe(connection, subscription) {
                    None => self.error(connection, id, "not_found", "Subscription not found."),
                    Some(ended) => {
                        self.result(connection, id, &Value::Null);
                        if ended == Subscription::Run {
                            self.cancel_run(connection, subscription);
                        }
                    }
                }
            }
            _ => self.call_service(connection, id, message)?,
        }
        Ok(())
    }

    fn call_service(&mut self, connection: usize, id: u64, message: &Value) -> Result<(), String> {
        check(
            message,
            &[("domain", Kind::Text), ("service", Kind::Text)],
            &[
                ("target", Kind::Object),
                ("service_data", Kind::Object),
                ("return_response", Kind::Flag),
            ],
        )?;
        if message["return_response"] == true {
            return Err("fake-ha does not simulate services with a response".into());
        }
        let text = |name: &str| message[name].as_str().unwrap_or("").to_owned();
        let service = (text("domain"), text("service"));
        if self.entities.missing_services.contains(&service) {
            let (domain, service) = service;
            let error = json!({
                "code": "not_found",
                "message": format!("Service {domain}.{service} not found."),
                "translation_key": "service_not_found",
                "translation_placeholders": {"domain": domain, "service": service},
                "translation_domain": "homeassistant",
            });
            self.refuse_with(connection, &id.into(), &error);
        } else {
            let mut context = self.entities.context();
            context["user_id"] = USER.into();
            self.result(connection, id, &json!({"context": context}));
        }
        Ok(())
    }
}
