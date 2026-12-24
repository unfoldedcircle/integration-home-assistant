// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The Unfolded Circle component of Home Assistant: its messages, the check for it, and where the
//! changes of states come from.
//!
//! Without the component the client subscribes to every state change of Home Assistant itself.
//! With it, the component sends the changes of the entities the Remote uses. A component that
//! becomes available later is found by asking again: see [`Component::repeat`].

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tracing::{debug, info, warn};

use super::protocol::{Fields, Key, Message, Outgoing, SendError, Session};
use crate::{Config, ProtocolError, RequestError};

/// The name of the component in Home Assistant.
const DOMAIN: &str = "unfoldedcircle";

/// After how many seconds the request for the component is repeated, each counted from the one
/// before.
const REPEATS: [u64; 7] = [5, 10, 20, 40, 80, 160, 320];

/// The state of an entity, as Home Assistant sent it.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityState {
    /// The identifier, such as `light.kitchen`. It always has a dot.
    pub entity_id: String,
    /// The state, such as `on`.
    pub state: String,
    /// The attributes.
    pub attributes: Fields,
}

/// What an answer or an event meant for the connection or its owner.
#[derive(Debug, PartialEq)]
pub enum Meaning {
    /// The client has a source of state changes: the component, or its own subscription.
    Source { component: bool },
    /// The answer to a states request.
    States { key: Key, states: Vec<EntityState> },
    /// A state has changed.
    Changed {
        entity: EntityState,
        time_fired: Option<OffsetDateTime>,
    },
    /// An entity is gone, by its identifier.
    Removed(String),
    /// The entities a user chose in Home Assistant.
    Entities(Vec<EntityState>),
    /// The connection is of no use.
    Fault(ProtocolError),
}

/// What the client knows of the component on one connection.
///
/// It keeps one request and one subscription of each purpose. A newer one replaces the one before,
/// whose answer and events are ignored from then on. The messages it makes are for the queue of
/// the connection, in their order.
#[derive(Debug)]
pub struct Component {
    remote_name: String,
    entities: Vec<String>,
    driver_version: String,
    found: bool,
    /// The request for the component that waits for its answer.
    info: Option<u32>,
    /// The states request that waits for its answer.
    states: Option<(u32, Key)>,
    /// The own subscription to every state change, while the component is not found.
    state_changes: Option<u32>,
    /// The subscription to the loading of components, while the component is not found.
    loading: Option<u32>,
    /// It is made once, also when it was refused.
    loading_asked: bool,
    /// The subscription with the component to the changes of the entities of the Remote.
    entity_changes: Option<u32>,
    /// The subscription with the component to the choice of a user.
    configuration: Option<u32>,
    /// The delays that are left.
    delays: std::slice::Iter<'static, u64>,
    /// When the request for the component is repeated.
    due: Option<Instant>,
}

impl Component {
    pub fn new(config: &Config) -> Self {
        Self {
            remote_name: config.remote_name.clone(),
            entities: config.subscribed_entities.clone(),
            driver_version: config.driver_version.clone(),
            found: false,
            info: None,
            states: None,
            state_changes: None,
            loading: None,
            loading_asked: false,
            entity_changes: None,
            configuration: None,
            delays: REPEATS.iter(),
            due: None,
        }
    }

    /// Whether the component answered on this connection.
    pub fn is_found(&self) -> bool {
        self.found
    }

    /// Asks for the component for the first time.
    pub fn start(
        &mut self,
        session: &mut Session,
        now: Instant,
    ) -> Result<Vec<Message>, SendError> {
        self.wait_for_next(now);
        self.ask(session)
    }

    /// When [`repeat`](Self::repeat) has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    /// Asks again if it is time. Requests for another reason, such as the one before a states
    /// request, neither move the next repeat nor count as one.
    pub fn repeat(
        &mut self,
        session: &mut Session,
        now: Instant,
    ) -> Result<Vec<Message>, SendError> {
        if self.due.is_none_or(|due| now < due) {
            return Ok(Vec::new());
        }
        self.wait_for_next(now);
        self.ask(session)
    }

    fn wait_for_next(&mut self, now: Instant) {
        let delay = self.delays.next().copied().map(Duration::from_secs);
        self.due = delay.and_then(|delay| now.checked_add(delay));
    }

    /// The request for the component, unless it is found.
    fn ask(&mut self, session: &mut Session) -> Result<Vec<Message>, SendError> {
        if self.found {
            return Ok(Vec::new());
        }
        let request = session.own_request("unfoldedcircle/info", Fields::new())?;
        if let Some(replaced) = self.info.replace(request.id) {
            session.own_forget(replaced);
        }
        Ok(vec![request.message])
    }

    /// Asks for states: the component for these entities, or Home Assistant for all. While the
    /// component is not found, it is asked for first. Returns the key of the request that this one
    /// replaces as well.
    pub fn get_states(
        &mut self,
        key: Key,
        entity_ids: &[String],
        session: &mut Session,
    ) -> Result<(Vec<Message>, Option<Key>), SendError> {
        let mut messages = self.ask(session)?;
        let request = if self.found {
            let data = json!({"entity_ids": entity_ids, "client_id": self.remote_name});
            session.own_request("unfoldedcircle/entities/states", with_data(data))?
        } else {
            session.own_request("get_states", Fields::new())?
        };
        let replaced = self.states.replace((request.id, key));
        if let Some((id, _)) = replaced {
            session.own_forget(id);
        }
        messages.push(request.message);
        Ok((messages, replaced.map(|(_, key)| key)))
    }

    /// Takes the name of the Remote, and tells it to the component if that is found.
    pub fn set_remote_name(
        &mut self,
        name: String,
        session: &mut Session,
    ) -> Result<Vec<Message>, SendError> {
        self.remote_name = name;
        let mut messages = Vec::new();
        if self.found {
            self.renew_configuration(session, &mut messages)?;
        }
        Ok(messages)
    }

    /// Takes the entities the Remote uses, and tells them to the component if that is found.
    pub fn set_entities(
        &mut self,
        entities: Vec<String>,
        session: &mut Session,
    ) -> Result<Vec<Message>, SendError> {
        self.entities = entities;
        let mut messages = Vec::new();
        if self.found {
            self.renew_configuration(session, &mut messages)?;
            self.renew_entity_changes(session, &mut messages)?;
        }
        Ok(messages)
    }

    /// Takes the result of a request or a subscription of the client itself. What has to be sent
    /// because of it is added to `messages`.
    pub fn on_result(
        &mut self,
        id: u32,
        outcome: Result<Value, RequestError>,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<Option<Meaning>, SendError> {
        let id = Some(id);
        if id == self.info {
            self.info = None;
            return match outcome {
                Ok(_) => self.on_found(session, messages).map(Some),
                Err(error) => {
                    debug!("The component is not found: {}", code_of(&error));
                    self.on_missing(session, messages).map(|()| None)
                }
            };
        }
        if let Some((_, key)) = self.states.take_if(|(states, _)| id == Some(*states)) {
            return Ok(match outcome {
                Ok(Value::Array(states)) => Some(Meaning::States {
                    key,
                    states: states_of(states),
                }),
                Ok(_) => {
                    warn!("Home Assistant answered a states request without a list");
                    None
                }
                Err(_) => Some(Meaning::Fault(ProtocolError::StatesRefused)),
            });
        }
        if id == self.state_changes {
            return Ok(Some(match outcome {
                Ok(_) => Meaning::Source { component: false },
                Err(_) => Meaning::Fault(ProtocolError::SubscriptionRefused),
            }));
        }
        // The rest is not vital: the connection stays without it.
        if let Err(error) = outcome {
            let refused = [
                (&mut self.loading, "the loading of components"),
                (&mut self.entity_changes, "the changes of entities"),
                (&mut self.configuration, "the choice of entities"),
            ];
            for (subscription, what) in refused {
                if subscription.take_if(|own| id == Some(*own)).is_some() {
                    let code = code_of(&error);
                    warn!("Home Assistant refused the subscription to {what}: {code}");
                }
            }
        }
        Ok(None)
    }

    /// Takes an event of a subscription of the client itself. What has to be sent because of it is
    /// added to `messages`.
    pub fn on_event(
        &mut self,
        id: u32,
        mut event: Value,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<Option<Meaning>, SendError> {
        let id = Some(id);
        if id == self.state_changes || id == self.entity_changes {
            return Ok(change_of(event));
        }
        if id == self.loading && event["data"]["component"] == DOMAIN {
            messages.extend(self.ask(session)?);
        }
        if id == self.configuration
            && let Some(Value::Array(states)) = event.get_mut("data").map(Value::take)
        {
            return Ok(Some(Meaning::Entities(states_of(states))));
        }
        Ok(None)
    }

    /// Changes over from the own subscriptions to those of the component.
    fn on_found(
        &mut self,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<Meaning, SendError> {
        info!("The Unfolded Circle component of Home Assistant is found");
        self.found = true;
        self.due = None;
        let own = [self.state_changes.take(), self.loading.take()];
        for id in own.into_iter().flatten() {
            session.own_forget(id);
            let fields = Fields::from_iter([("subscription".to_owned(), id.into())]);
            messages.push(session.send("unsubscribe_events", fields)?.message);
        }
        self.renew_configuration(session, messages)?;
        self.renew_entity_changes(session, messages)?;
        Ok(Meaning::Source { component: true })
    }

    /// Subscribes to what tells the state changes and the component without the component.
    fn on_missing(
        &mut self,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<(), SendError> {
        if self.state_changes.is_none() {
            let subscription = subscribe_events("state_changed", session)?;
            self.state_changes = Some(subscription.id);
            messages.push(subscription.message);
        }
        if !self.loading_asked {
            self.loading_asked = true;
            let subscription = subscribe_events("component_loaded", session)?;
            self.loading = Some(subscription.id);
            messages.push(subscription.message);
        }
        Ok(())
    }

    fn renew_configuration(
        &mut self,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<(), SendError> {
        if let Some(id) = self.configuration.take() {
            let kind = "unfoldedcircle/event/configure/unsubscribe";
            messages.push(self.unsubscribe(kind, id, session)?);
        }
        let data = json!({"client_id": self.remote_name, "version": self.driver_version});
        let kind = "unfoldedcircle/event/configure/subscribe";
        let subscription = session.own_subscribe(kind, with_data(data))?;
        self.configuration = Some(subscription.id);
        messages.push(subscription.message);
        Ok(())
    }

    fn renew_entity_changes(
        &mut self,
        session: &mut Session,
        messages: &mut Vec<Message>,
    ) -> Result<(), SendError> {
        if let Some(id) = self.entity_changes.take() {
            let kind = "unfoldedcircle/event/entities/unsubscribe";
            messages.push(self.unsubscribe(kind, id, session)?);
        }
        let data = json!({"entities": self.entities, "client_id": self.remote_name});
        let kind = "unfoldedcircle/event/entities/subscribe";
        let subscription = session.own_subscribe(kind, with_data(data))?;
        self.entity_changes = Some(subscription.id);
        messages.push(subscription.message);
        Ok(())
    }

    /// Ends a subscription with the component.
    fn unsubscribe(
        &self,
        kind: &str,
        id: u32,
        session: &mut Session,
    ) -> Result<Message, SendError> {
        session.own_forget(id);
        let data = json!({"client_id": self.remote_name, "subscription_id": id});
        Ok(session.send(kind, with_data(data))?.message)
    }
}

fn subscribe_events(event_type: &str, session: &mut Session) -> Result<Outgoing, SendError> {
    let fields = Fields::from_iter([("event_type".to_owned(), event_type.into())]);
    session.own_subscribe("subscribe_events", fields)
}

fn with_data(data: Value) -> Fields {
    Fields::from_iter([("data".to_owned(), data)])
}

/// What a log may show of an error: its text can name what the user has at home.
fn code_of(error: &RequestError) -> &str {
    match error {
        RequestError::Failed { code, .. } => code,
        _ => "",
    }
}

/// Reads a list of states. An entry that is none is left out.
fn states_of(states: Vec<Value>) -> Vec<EntityState> {
    let sent = states.len();
    let states: Vec<EntityState> = states.into_iter().filter_map(listed_state).collect();
    if states.len() < sent {
        let left_out = sent - states.len();
        warn!("{left_out} states without a valid identifier or without attributes are left out");
    }
    states
}

fn listed_state(state: Value) -> Option<EntityState> {
    let Value::Object(mut state) = state else {
        return None;
    };
    let entity_id = entity_id_of(&mut state)?;
    let Some(Value::Object(attributes)) = state.remove("attributes") else {
        return None;
    };
    let state = match state.remove("state") {
        Some(Value::String(state)) => state,
        _ => String::new(),
    };
    Some(EntityState {
        entity_id,
        state,
        attributes,
    })
}

/// Reads the event of a changed state. That of a removed entity has the new state `null`.
fn change_of(mut event: Value) -> Option<Meaning> {
    let time_fired = event.get("time_fired").and_then(Value::as_str);
    let time_fired = time_fired.and_then(|time| OffsetDateTime::parse(time, &Rfc3339).ok());
    let mut data = event.get_mut("data")?.take();
    let data = data.as_object_mut()?;
    let entity_id = entity_id_of(data)?;
    let mut new_state = match data.remove("new_state")? {
        Value::Object(new_state) => new_state,
        Value::Null => return Some(Meaning::Removed(entity_id)),
        _ => return None,
    };
    let Some(Value::String(state)) = new_state.remove("state") else {
        return None;
    };
    let attributes = match new_state.remove("attributes") {
        Some(Value::Object(attributes)) => attributes,
        None | Some(Value::Null) => Fields::new(),
        Some(_) => return None,
    };
    let entity = EntityState {
        entity_id,
        state,
        attributes,
    };
    (!entity.state.is_empty()).then_some(Meaning::Changed { entity, time_fired })
}

fn entity_id_of(fields: &mut Fields) -> Option<String> {
    match fields.remove("entity_id") {
        Some(Value::String(entity_id)) if entity_id.contains('.') => Some(entity_id),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
