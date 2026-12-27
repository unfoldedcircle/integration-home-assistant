// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The own subscription to the entities the Remotes use, while the component is not found.
//!
//! It is one `subscribe_entities`. Home Assistant cannot change a subscription, so another set of
//! entities replaces it: `unsubscribe_events`, then a new one, whose first event has every state
//! again. One replacement follows the other: a set that changes before Home Assistant has answered
//! is sent after the answer, and only the last one counts.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::Value;
use tracing::{debug, warn};

use super::component::{Done, Meaning, unsubscribe_events};
use super::protocol::{Fields, SendError, Session};
use super::short::ShortStates;

/// How long the first states of a subscription may take. Then it is ended and sent again.
const FIRST_STATES_LIMIT: Duration = Duration::from_secs(60);

/// The entities the Remotes use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsedEntities {
    /// Their identifiers. One that is not in the form of Home Assistant, such as that of an entity
    /// of the driver itself, is only named to the component.
    pub entities: Vec<String>,
    /// Whether a Remote is subscribed to all entities. Without the component, all are followed
    /// then. The component only gets the identifiers.
    pub all: bool,
}

impl From<Vec<String>> for UsedEntities {
    /// These entities and no others.
    fn from(entities: Vec<String>) -> Self {
        Self {
            entities,
            all: false,
        }
    }
}

/// Counts what was asked for with [`set_subscribed_entities`] and [`resubscribe`]. A later one is
/// greater. The set a connection starts with has the default.
///
/// [`set_subscribed_entities`]: crate::HaClient::set_subscribed_entities
/// [`resubscribe`]: crate::HaClient::resubscribe
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Revision(u64);

impl Revision {
    fn next(self) -> Self {
        Self(self.0 + 1)
    }

    /// As the content of an answer.
    pub(crate) fn into_value(self) -> Value {
        self.0.into()
    }

    pub(crate) fn from_value(value: &Value) -> Self {
        Self(value.as_u64().unwrap_or_default())
    }
}

/// What a subscription names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Named {
    /// Nothing: there is no subscription. Home Assistant takes an empty list for all.
    None,
    /// These, sorted, each once.
    Only(BTreeSet<String>),
    All,
}

impl Named {
    fn of(used: &UsedEntities) -> Self {
        if used.all {
            return Self::All;
        }
        let valid = used.entities.iter().filter(|id| is_valid(id));
        let entities: BTreeSet<String> = valid.cloned().collect();
        if entities.is_empty() {
            Self::None
        } else {
            Self::Only(entities)
        }
    }
}

/// Whether an identifier has the form of Home Assistant (`valid_entity_id` in its `core.py`): a
/// domain and an object, both of `a` to `z`, digits and underscores, without an underscore at
/// either end or two in a row in the domain or the object. Home Assistant refuses a whole
/// subscription for one other identifier. It takes one with upper case, but answers with another
/// name.
fn is_valid(entity_id: &str) -> bool {
    let allowed = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_';
    let part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('_')
            && !part.ends_with('_')
            && !part.contains("__")
            && part.bytes().all(allowed)
    };
    let parts = entity_id.split_once('.');
    parts.is_some_and(|(domain, object)| part(domain) && part(object))
}

/// The subscription there is.
#[derive(Debug)]
struct Subscription {
    id: u32,
    named: Named,
    /// Whether Home Assistant has confirmed it.
    confirmed: bool,
    /// When it was made, until its first states have come.
    awaited: Option<Instant>,
    states: ShortStates,
}

/// Follows the used entities, from the moment the component is not found until it is.
#[derive(Debug)]
pub struct UsedStates {
    wanted: Named,
    revision: Revision,
    /// Whether the entities are followed by the client itself.
    active: bool,
    subscription: Option<Subscription>,
}

impl UsedStates {
    pub fn new(used: &UsedEntities) -> Self {
        Self {
            wanted: Named::of(used),
            revision: Revision::default(),
            active: false,
            subscription: None,
        }
    }

    /// The one of the first states that come next, or came last.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Whether this is the identifier of the subscription.
    pub fn is(&self, id: u32) -> bool {
        self.subscription.as_ref().is_some_and(|own| own.id == id)
    }

    /// The component is not found: subscribes, unless that was done before.
    pub fn start(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        if self.active {
            return Ok(());
        }
        self.active = true;
        self.renew(session, now, done)
    }

    /// The component is found: ends the subscription, for good.
    pub fn stop(&mut self, session: &mut Session, done: &mut Done) -> Result<(), SendError> {
        self.active = false;
        self.end(session, done)
    }

    /// Takes the used entities. A set that is the same for Home Assistant changes nothing.
    pub fn set(
        &mut self,
        used: &UsedEntities,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        let wanted = Named::of(used);
        if wanted == self.wanted {
            return Ok(());
        }
        self.wanted = wanted;
        self.revision = self.revision.next();
        let waits = self.subscription.as_ref().is_some_and(|own| !own.confirmed);
        if !self.active || waits {
            return Ok(());
        }
        self.renew(session, now, done)
    }

    /// Subscribes again to the same entities. If first states are still to come, they are what is
    /// asked for, and nothing is sent.
    pub fn resubscribe(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        let own = self.subscription.as_ref();
        if own.is_none_or(|own| own.awaited.is_some()) {
            return Ok(());
        }
        self.revision = self.revision.next();
        self.renew(session, now, done)
    }

    /// Home Assistant has confirmed the subscription.
    pub fn on_confirmed(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        let Some(own) = &mut self.subscription else {
            return Ok(());
        };
        own.confirmed = true;
        done.meanings.push(Meaning::Source { component: false });
        if own.named == self.wanted {
            return Ok(());
        }
        self.renew(session, now, done)
    }

    /// Takes an event of the subscription.
    pub fn on_event(&mut self, event: &Value, done: &mut Done) {
        // Home Assistant confirms the subscription before its first event.
        let Some(own) = self.subscription.as_mut().filter(|own| own.confirmed) else {
            return;
        };
        let told = own.states.take(event);
        if own.awaited.is_none() {
            let changed = told.changed.into_iter().map(|change| Meaning::Changed {
                entity: change.entity,
                time_fired: change.time_fired,
            });
            done.meanings.extend(changed);
            let removed = told.removed.into_iter().map(Meaning::Removed);
            done.meanings.extend(removed);
        } else if told.first {
            own.awaited = None;
            let states = told.changed.into_iter().map(|change| change.entity);
            let missing = match &own.named {
                Named::Only(ids) => {
                    let missing = ids.iter().filter(|id| !own.states.knows(id));
                    missing.cloned().collect()
                }
                Named::None | Named::All => Vec::new(),
            };
            done.meanings.push(Meaning::First {
                revision: self.revision,
                states: states.collect(),
                missing,
                whole: own.named == Named::All,
            });
        }
    }

    /// When [`repeat`](Self::repeat) has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        let awaited = self.subscription.as_ref()?.awaited?;
        awaited.checked_add(FIRST_STATES_LIMIT)
    }

    /// Subscribes again if the first states have not come in time.
    pub fn repeat(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        if self.deadline().is_none_or(|due| now < due) {
            return Ok(());
        }
        warn!("Home Assistant has not sent the states of the used entities, asking again");
        self.renew(session, now, done)
    }

    /// Ends the subscription there is, and makes the one that is wanted now.
    fn renew(
        &mut self,
        session: &mut Session,
        now: Instant,
        done: &mut Done,
    ) -> Result<(), SendError> {
        self.end(session, done)?;
        let mut fields = Fields::new();
        match &self.wanted {
            Named::None => {
                // There is no answer to wait for, and no state to come.
                done.meanings.push(Meaning::Source { component: false });
                done.meanings.push(Meaning::First {
                    revision: self.revision,
                    states: Vec::new(),
                    missing: Vec::new(),
                    whole: false,
                });
                return Ok(());
            }
            Named::Only(ids) => {
                debug!("Following {} entities", ids.len());
                fields.insert("entity_ids".to_owned(), ids.iter().cloned().collect());
            }
            Named::All => debug!("Following all entities"),
        }
        let request = session.own_subscribe("subscribe_entities", fields)?;
        done.messages.push(request.message);
        self.subscription = Some(Subscription {
            id: request.id,
            named: self.wanted.clone(),
            confirmed: false,
            awaited: Some(now),
            states: ShortStates::default(),
        });
        Ok(())
    }

    /// Ends the subscription. Its answer and its events are ignored from now on.
    fn end(&mut self, session: &mut Session, done: &mut Done) -> Result<(), SendError> {
        if let Some(own) = self.subscription.take() {
            done.messages.push(unsubscribe_events(own.id, session)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
