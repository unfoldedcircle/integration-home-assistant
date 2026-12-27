// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The Unfolded Circle component of Home Assistant: its messages, the check for it, and where the
//! changes of states come from.
//!
//! Without the component the client subscribes to the entities the Remotes use itself, see
//! [`UsedStates`]. With it, the component sends their changes. A component that becomes available
//! later is found by asking again: see [`Component::repeat`].

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tracing::{debug, error, info, warn};

use super::protocol::{Fields, Key, Message, SendError, Session};
use super::used::{Revision, UsedEntities, UsedStates};
use crate::{Config, ProtocolError, RequestError};

/// The name of the component in Home Assistant.
const DOMAIN: &str = "unfoldedcircle";

/// After how many seconds the request for the component is repeated, each counted from the one
/// before.
const REPEATS: [u64; 7] = [5, 10, 20, 40, 80, 160, 320];

/// The first version of Home Assistant that has `subscribe_entities`.
const OLDEST_VERSION: &str = "2022.4";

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
    /// The client has a source of state changes: the component, or its own subscription, which it
    /// needs only if an entity is used. It can be told more than once.
    Source { component: bool },
    /// The first states of the own subscription, or that there is none.
    First {
        revision: Revision,
        states: Vec<EntityState>,
        missing: Vec<String>,
        whole: bool,
    },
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

/// What follows from something that happened.
#[derive(Debug, Default)]
pub struct Done {
    /// The messages for the queue of the connection, in their order.
    pub messages: Vec<Message>,
    /// What it meant, in this order.
    pub meanings: Vec<Meaning>,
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
    /// The version of Home Assistant.
    ha_version: String,
    found: bool,
    /// The request for the component that waits for its answer.
    info: Option<u32>,
    /// The states request that waits for its answer.
    states: Option<(u32, Key)>,
    /// The own subscription to the used entities, while the component is not found.
    used: UsedStates,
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
            entities: config.subscribed_entities.entities.clone(),
            driver_version: config.driver_version.clone(),
            ha_version: String::new(),
            found: false,
            info: None,
            states: None,
            used: UsedStates::new(&config.subscribed_entities),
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

    /// Which set of used entities the client follows itself, or will follow.
    pub fn revision(&self) -> Revision {
        self.used.revision()
    }

    /// Asks for the component for the first time, on a Home Assistant with this version.
    pub fn start(
        &mut self,
        ha_version: &str,
        session: &mut Session,
        now: Instant,
    ) -> Result<Vec<Message>, SendError> {
        ha_version.clone_into(&mut self.ha_version);
        self.wait_for_next(now);
        self.ask(session)
    }

    /// When [`repeat`](Self::repeat) has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        self.due.into_iter().chain(self.used.deadline()).min()
    }

    /// Asks again if it is time, for the component or for the first states of the used entities.
    /// Requests for the component for another reason, such as the one before a states request,
    /// neither move the next repeat nor count as one.
    pub fn repeat(&mut self, session: &mut Session, now: Instant) -> Result<Done, SendError> {
        let mut done = Done::default();
        self.used.repeat(session, now, &mut done)?;
        if self.due.is_some_and(|due| due <= now) {
            self.wait_for_next(now);
            done.messages.extend(self.ask(session)?);
        }
        Ok(done)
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

    /// Takes the entities the Remotes use, and tells them to the component if that is found, or
    /// follows them.
    pub fn set_entities(
        &mut self,
        entities: UsedEntities,
        session: &mut Session,
        now: Instant,
    ) -> Result<Done, SendError> {
        let mut done = Done::default();
        self.used.set(&entities, session, now, &mut done)?;
        self.entities = entities.entities;
        if self.found {
            self.renew_configuration(session, &mut done.messages)?;
            self.renew_entity_changes(session, &mut done.messages)?;
        }
        Ok(done)
    }

    /// Asks for the first states of the used entities again, if the client follows them itself.
    pub fn resubscribe(&mut self, session: &mut Session, now: Instant) -> Result<Done, SendError> {
        let mut done = Done::default();
        self.used.resubscribe(session, now, &mut done)?;
        Ok(done)
    }

    /// Takes the result of a request or a subscription of the client itself.
    pub fn on_result(
        &mut self,
        id: u32,
        outcome: Result<Value, RequestError>,
        session: &mut Session,
        now: Instant,
    ) -> Result<Done, SendError> {
        let mut done = Done::default();
        if self.used.is(id) {
            match outcome {
                Ok(_) => self.used.on_confirmed(session, now, &mut done)?,
                Err(error) => {
                    self.log_refusal(code_of(&error));
                    let fault = Meaning::Fault(ProtocolError::SubscriptionRefused);
                    done.meanings.push(fault);
                }
            }
            return Ok(done);
        }
        let id = Some(id);
        if id == self.info {
            self.info = None;
            match outcome {
                Ok(_) => self.on_found(session, &mut done)?,
                Err(error) => {
                    debug!("The component is not found: {}", code_of(&error));
                    self.on_missing(session, now, &mut done)?;
                }
            }
            return Ok(done);
        }
        if let Some((_, key)) = self.states.take_if(|(states, _)| id == Some(*states)) {
            match outcome {
                Ok(Value::Array(states)) => done.meanings.push(Meaning::States {
                    key,
                    states: states_of(states),
                }),
                Ok(_) => warn!("Home Assistant answered a states request without a list"),
                Err(_) => {
                    let fault = Meaning::Fault(ProtocolError::StatesRefused);
                    done.meanings.push(fault);
                }
            }
            return Ok(done);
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
        Ok(done)
    }

    /// Takes an event of a subscription of the client itself.
    pub fn on_event(
        &mut self,
        id: u32,
        mut event: Value,
        session: &mut Session,
    ) -> Result<Done, SendError> {
        let mut done = Done::default();
        if self.used.is(id) {
            self.used.on_event(&event, &mut done);
            return Ok(done);
        }
        let id = Some(id);
        if id == self.entity_changes {
            done.meanings.extend(change_of(event));
            return Ok(done);
        }
        if id == self.loading && event["data"]["component"] == DOMAIN {
            done.messages.extend(self.ask(session)?);
        }
        if id == self.configuration
            && let Some(Value::Array(states)) = event.get_mut("data").map(Value::take)
        {
            done.meanings.push(Meaning::Entities(states_of(states)));
        }
        Ok(done)
    }

    /// Changes over from the own subscriptions to those of the component.
    fn on_found(&mut self, session: &mut Session, done: &mut Done) -> Result<(), SendError> {
        info!("The Unfolded Circle component of Home Assistant is found");
        self.found = true;
        self.due = None;
        self.used.stop(session, done)?;
        if let Some(id) = self.loading.take() {
            done.messages.push(unsubscribe_events(id, session)?);
        }
        self.renew_configuration(session, &mut done.messages)?;
        self.renew_entity_changes(session, &mut done.messages)?;
        done.meanings.push(Meaning::Source { component: true });
        Ok(())
    }

    /// Subscribes to the used entities, and to what tells the component.
    fn on_missing(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        self.used.start(session, now, done)?;
        if !self.loading_asked {
            self.loading_asked = true;
            let fields = Fields::from_iter([("event_type".to_owned(), "component_loaded".into())]);
            let subscription = session.own_subscribe("subscribe_events", fields)?;
            self.loading = Some(subscription.id);
            done.messages.push(subscription.message);
        }
        Ok(())
    }

    /// Says why the client cannot follow the used entities.
    fn log_refusal(&self, code: &str) {
        let version = &self.ha_version;
        if code == "unknown_command" {
            error!("Home Assistant {version} is too old: {OLDEST_VERSION} or newer is required");
        } else {
            error!("Home Assistant refused the subscription to the used entities: {code}");
        }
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

/// Ends a subscription of the client itself with Home Assistant. Its answer and its events are
/// ignored from now on.
pub(super) fn unsubscribe_events(id: u32, session: &mut Session) -> Result<Message, SendError> {
    session.own_forget(id);
    let fields = Fields::from_iter([("subscription".to_owned(), id.into())]);
    Ok(session.send("unsubscribe_events", fields)?.message)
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

/// Reads the event of a changed state, as the component sends it. That of a removed entity has the new state `null`.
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
    Some(Meaning::Changed { entity, time_fired })
}

fn entity_id_of(fields: &mut Fields) -> Option<String> {
    match fields.remove("entity_id") {
        Some(Value::String(entity_id)) if entity_id.contains('.') => Some(entity_id),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
