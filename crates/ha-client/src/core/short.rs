// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The short form in which Home Assistant answers `subscribe_entities`.
//!
//! An event has whole states in `a`, what has changed in `c`, with `+` and `-`, and the entities
//! that are gone in `r`. A change has only what is different, so the last state of each entity is
//! kept here, one [`ShortStates`] for each subscription.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use time::OffsetDateTime;

use super::EntityState;

/// The last states of the entities of one subscription.
///
/// The `Debug` output shows what the user has at home: do not log it.
#[derive(Debug, Default)]
pub struct ShortStates {
    known: HashMap<String, EntityState>,
    /// The first states have come.
    started: bool,
}

/// What one event has told.
///
/// The `Debug` output shows what the user has at home: do not log it.
#[derive(Debug, Default, PartialEq)]
pub struct ShortEvent {
    /// These are the first states of the subscription: true for its first event whose `a` is an
    /// object. An empty one counts, then Home Assistant has none of the named entities.
    pub first: bool,
    /// The entities that were added or have changed, ordered by their identifiers.
    pub changed: Vec<ShortChange>,
    /// The identifiers of the entities that are gone.
    pub removed: Vec<String>,
}

/// An entity that was added or has changed.
#[derive(Debug, PartialEq)]
pub struct ShortChange {
    /// The whole new state.
    pub entity: EntityState,
    /// When it happened, by the clock of Home Assistant: the last update of a change. A whole state
    /// has none, its times can be long ago.
    pub time_fired: Option<OffsetDateTime>,
}

impl ShortStates {
    /// Whether the state of this entity is known. That a named entity is not means something only
    /// from the event with [`ShortEvent::first`] on: then Home Assistant does not have it. Before,
    /// no entity is known.
    pub fn knows(&self, entity_id: &str) -> bool {
        self.known.contains_key(entity_id)
    }

    /// Takes an event of the subscription. What is not understood says nothing:
    ///
    /// - an entry of `a` that is no object, and an identifier without a dot in `a` or `r`,
    /// - a change in `c` of an entity that is not known.
    ///
    /// Of an entry of `a` that is an object, a state that is no text is empty, and attributes that
    /// are no object are none. A change in `c` that has nothing understood reports the entity as it
    /// was.
    pub fn take(&mut self, event: &Value) -> ShortEvent {
        // The identifiers of what was added or changed, with the time of the change.
        let mut touched = BTreeMap::new();
        let added = event["a"].as_object();
        let first = !self.started && added.is_some();
        self.started |= first;
        for (id, state) in added.into_iter().flatten() {
            if !id.contains('.') || !state.is_object() {
                continue;
            }
            let new = EntityState {
                entity_id: id.clone(),
                state: state["s"].as_str().unwrap_or_default().to_owned(),
                attributes: state["a"].as_object().cloned().unwrap_or_default(),
            };
            self.known.insert(id.clone(), new);
            touched.insert(id, None);
        }
        for (id, change) in event["c"].as_object().into_iter().flatten() {
            let Some(entity) = self.known.get_mut(id) else {
                continue;
            };
            let (new, gone) = (&change["+"], &change["-"]);
            if let Some(state) = new["s"].as_str() {
                state.clone_into(&mut entity.state);
            }
            let attributes = new["a"].as_object().cloned().unwrap_or_default();
            entity.attributes.extend(attributes);
            for name in gone["a"].as_array().into_iter().flatten() {
                entity.attributes.remove(name.as_str().unwrap_or_default());
            }
            // The last update, which is left out if it is also the last change of the state.
            let time = |name| new.get(name).and_then(time_of);
            touched.insert(id, time("lu").or_else(|| time("lc")));
        }
        let changed = touched.into_iter().filter_map(|(id, time_fired)| {
            let entity = self.known.get(id)?.clone();
            Some(ShortChange { entity, time_fired })
        });
        let changed = changed.collect();
        let removed = event["r"].as_array().into_iter().flatten();
        let removed: Vec<String> = removed
            .filter_map(|id| Some(id.as_str()?.to_owned()))
            .filter(|id| id.contains('.'))
            .collect();
        for id in &removed {
            self.known.remove(id);
        }
        ShortEvent {
            first,
            changed,
            removed,
        }
    }
}

/// A time of the short form: seconds since 1970, with a fraction.
fn time_of(seconds: &Value) -> Option<OffsetDateTime> {
    // The cast saturates, and what is out of range is refused.
    let nanoseconds = (seconds.as_f64()? * 1e9) as i128;
    OffsetDateTime::from_unix_timestamp_nanos(nanoseconds).ok()
}

#[cfg(test)]
mod tests;
