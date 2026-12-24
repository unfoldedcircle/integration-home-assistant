// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Which entities of Home Assistant a Remote is offered, kept as they are in Home Assistant.
//!
//! The SDK has the entities, answers the requests of a Remote and sends it what changes (ADR 0003). A
//! [`Catalog`] belongs to one connection and gives the SDK what Home Assistant reports: the whole list
//! after connecting, then each change. The SDK finds out what is different.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use ha_client::{EntityState, HaClient, Key, RequestError};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::{debug, info, warn};
use ucr_integration::hub::{EntityList, HubHandle, RefreshRequest};
use ucr_integration::supervisor::ConnectError;
use ucr_integration::{RemoteInfo, Subscribed};

use crate::entities::{self, Commands, Offered};

/// How long the first list waits for the name of the Remote, which the component of Home Assistant
/// needs. A Remote tells it right after it has connected.
const NAME_WAIT: Duration = Duration::from_secs(1);

/// How long the first list of a connection may take. Then it is asked for again.
const FIRST_LIST_LIMIT: Duration = Duration::from_secs(60);

/// What the component of Home Assistant has to know of the Remotes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RemoteView {
    /// The host name of a Remote. Empty while it is not known.
    pub(crate) name: String,
    /// The entities the Remotes use, sorted.
    pub(crate) used: Vec<String>,
    /// A Remote uses none so far: it has to be offered every entity.
    everything: bool,
}

impl RemoteView {
    /// Reads it from the connected Remotes. Without one it stays as it is.
    ///
    /// The component knows a connection by the name of one Remote: the one that is awake and
    /// connected last, since a Remote that connects again can still have its old connection. A name
    /// that this Remote has not told yet stays the one before. The entities are those of all, so that
    /// no Remote loses one it uses.
    pub(crate) fn update(&mut self, remotes: &[RemoteInfo]) {
        let awake = remotes.iter().rev().find(|remote| remote.awake);
        let Some(named) = awake.or(remotes.last()) else {
            return;
        };
        if let Some(name) = &named.hostname {
            self.name.clone_from(name);
        }
        let mut used = BTreeSet::new();
        self.everything = false;
        for remote in remotes {
            match &remote.subscribed {
                Subscribed::Only(ids) if !ids.is_empty() => used.extend(ids.iter().cloned()),
                // For all entities a Remote names none, and the component sends no changes for
                // them, as today.
                _ => self.everything = true,
            }
        }
        self.used = used.into_iter().collect();
    }

    /// The entities a request for the states names. For none, the component gives all it has.
    fn asked(&self) -> Vec<String> {
        if self.everything {
            Vec::new()
        } else {
            self.used.clone()
        }
    }
}

/// A request for the states that Home Assistant has not answered yet.
struct Reading {
    key: Key,
    /// Whether an entity that is not in the answer is gone.
    whole: bool,
}

pub(crate) struct Catalog {
    hub: HubHandle,
    commands: Commands,
    client: HaClient,
    remote: RemoteView,
    /// Whether the states come from the component.
    component: bool,
    reading: Option<Reading>,
    /// The whole list is not asked for yet: it waits for the name of the Remote.
    awaits_name: bool,
    /// When the whole list is asked for, whatever has come until then.
    due: Option<Instant>,
    /// Whether this connection has given its first list.
    loaded: bool,
    /// The component has sent the entities a user chose, and no Remote has read them yet.
    chosen: bool,
    /// The entities given to the SDK on this connection, to take them back one by one.
    offered: HashMap<String, Offered>,
    /// The requests of a Remote that wait for the answer of Home Assistant.
    waiting: Vec<oneshot::Sender<()>>,
}

/// The connection cannot go on: the driver stops, or the client does.
fn failed(error: impl std::fmt::Display) -> ConnectError {
    ConnectError::Unreachable(error.to_string())
}

impl Catalog {
    pub(crate) fn new(
        hub: HubHandle,
        commands: Commands,
        client: HaClient,
        remote: RemoteView,
    ) -> Self {
        Self {
            hub,
            commands,
            client,
            remote,
            component: false,
            reading: None,
            awaits_name: false,
            due: None,
            loaded: false,
            chosen: false,
            offered: HashMap::new(),
            waiting: Vec::new(),
        }
    }

    /// The connection can be used, or the component was found on it: reads the whole list.
    pub(crate) async fn start(&mut self, component: bool) -> Result<(), ConnectError> {
        self.component = component;
        if component && self.remote.name.is_empty() {
            self.awaits_name = true;
            self.due = Some(Instant::now() + NAME_WAIT);
            return Ok(());
        }
        self.read(true).await
    }

    /// Waits until the whole list is to be asked for: the Remote has not told its name, or Home
    /// Assistant has not answered.
    pub(crate) async fn overdue(&self) {
        match self.due {
            Some(due) => tokio::time::sleep_until(due).await,
            None => std::future::pending().await,
        }
    }

    /// Asks for the whole list, see [`overdue`](Self::overdue).
    pub(crate) async fn read_overdue(&mut self) -> Result<(), ConnectError> {
        if !self.awaits_name {
            warn!("Home Assistant has not sent its entities, asking again");
        }
        self.read(true).await
    }

    /// The Remote has told its name, or uses other entities, or there is another Remote.
    pub(crate) async fn remote_changed(&mut self, remote: RemoteView) -> Result<(), ConnectError> {
        if remote == self.remote {
            return Ok(());
        }
        let renamed = remote.name != self.remote.name;
        let changed = remote.used != self.remote.used;
        let known = &self.remote.used;
        let grown = remote.used.iter().any(|id| !known.contains(id));
        self.remote = remote;
        if renamed {
            let name = self.remote.name.clone();
            self.client.set_remote_name(name).await.or_else(ended)?;
        }
        if changed {
            let used = self.remote.used.clone();
            let sent = self.client.set_subscribed_entities(used).await;
            sent.or_else(ended)?;
        }
        match self.component {
            true if renamed => self.read(true).await,
            // The component has not reported a new entity so far: what is known of it can be old.
            true if grown && !self.awaits_name => self.read(false).await,
            _ => Ok(()),
        }
    }

    /// Asks Home Assistant for the states.
    async fn read(&mut self, whole: bool) -> Result<(), ConnectError> {
        let key = self.client.new_key();
        // A request that was not answered yet is replaced, and so is what it was for.
        let whole = whole || self.reading.as_ref().is_some_and(|reading| reading.whole);
        self.reading = Some(Reading { key, whole });
        self.awaits_name = false;
        self.due = (!self.loaded).then(|| Instant::now() + FIRST_LIST_LIMIT);
        let entities = self.remote.asked();
        self.client.get_states(key, entities).await.or_else(ended)
    }

    /// A Remote asks for the entities or their states. `done` is told when they are up to date.
    ///
    /// Without the component every change has been reported: there is nothing to read. The component
    /// reports only the entities the Remote uses, so it is asked again, as for each request today.
    pub(crate) async fn refresh(
        &mut self,
        what: RefreshRequest,
        done: oneshot::Sender<()>,
    ) -> Result<(), ConnectError> {
        let available = what == RefreshRequest::AvailableEntities;
        if !self.component || (available && std::mem::take(&mut self.chosen)) {
            // An error means that nobody waits any more.
            let _ = done.send(());
            return Ok(());
        }
        // Nobody waits any more for an answer that has not come in time.
        self.waiting.retain(|done| !done.is_closed());
        self.waiting.push(done);
        if self.awaits_name {
            return Ok(());
        }
        // The states are only those the Remote uses and those chosen for it. The others stay offered:
        // a user may be choosing from them.
        self.read(available).await
    }

    /// The answer to a request for the states.
    pub(crate) async fn states(
        &mut self,
        key: Key,
        states: Vec<EntityState>,
    ) -> Result<(), ConnectError> {
        let Some(reading) = self.reading.take_if(|reading| reading.key == key) else {
            return Ok(());
        };
        let whole = reading.whole || !self.loaded;
        if whole {
            self.offered.clear();
        }
        let list = self.list(&states);
        let (read, offered) = (states.len(), list.len());
        if whole {
            let entities = &self.offered;
            self.commands.retain(|id| entities.contains_key(id));
            list.replace_all().await.map_err(failed)?;
            info!(read, offered, "the entities of Home Assistant are loaded");
        } else {
            list.apply().await.map_err(failed)?;
            debug!(read, offered, "the states of Home Assistant are read");
        }
        self.loaded = true;
        self.due = None;
        for done in self.waiting.drain(..) {
            let _ = done.send(());
        }
        Ok(())
    }

    /// The entities a user has chosen for the Remote in Home Assistant, with their states. The next
    /// request for the available entities is answered with them, and not read from Home Assistant.
    pub(crate) async fn chosen(&mut self, states: &[EntityState]) -> Result<(), ConnectError> {
        info!(
            entities = states.len(),
            "entities were chosen in Home Assistant"
        );
        self.list(states).apply().await.map_err(failed)?;
        self.chosen = true;
        Ok(())
    }

    /// An entity is new, or its state or anything else about it has changed.
    pub(crate) async fn changed(&mut self, entity: EntityState) -> Result<(), ConnectError> {
        // Before the first list, every change is in that list.
        if !self.loaded {
            return Ok(());
        }
        let list = self.list(std::slice::from_ref(&entity));
        if list.is_empty() {
            return Ok(());
        }
        list.apply().await.map_err(failed)
    }

    /// An entity is gone, or has another identifier now.
    pub(crate) async fn removed(&mut self, entity_id: &str) -> Result<(), ConnectError> {
        let Some(offered) = self.offered.remove(entity_id) else {
            return Ok(());
        };
        info!(entity_id, "the entity was removed from Home Assistant");
        self.commands.retain(|id| id != entity_id);
        offered.remove().await.map_err(failed)
    }

    /// The entities that are offered of these.
    fn list(&mut self, states: &[EntityState]) -> EntityList {
        let mut list = self.hub.entity_list();
        for state in states {
            match entities::put(&mut list, state, &self.commands) {
                Ok(Some(offered)) => {
                    self.offered.insert(state.entity_id.clone(), offered);
                }
                Ok(None) => {}
                Err(reason) => {
                    let entity_id = &state.entity_id;
                    warn!(entity_id, %reason, "the entity cannot be converted");
                }
            }
        }
        list
    }
}

/// What a request that was not sent means. The end of the connection is reported as an event.
fn ended(error: RequestError) -> Result<(), ConnectError> {
    match error {
        RequestError::ConnectionEnded => Ok(()),
        error => Err(failed(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, used: &[&str], everything: bool) -> RemoteView {
        RemoteView {
            name: name.into(),
            used: used.iter().map(|id| (*id).to_owned()).collect(),
            everything,
        }
    }

    #[test]
    fn a_request_names_the_used_entities_unless_a_remote_uses_none() {
        assert_eq!(view("a", &["switch.a"], false).asked(), ["switch.a"]);
        assert_eq!(view("a", &["switch.a"], true).asked(), [""; 0]);
    }

    #[test]
    fn without_a_remote_the_last_one_stays_known() {
        let mut known = view("a", &["switch.a"], false);
        known.update(&[]);
        assert_eq!(known, view("a", &["switch.a"], false));
    }
}
