// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Which entities of Home Assistant a Remote is offered, kept as they are in Home Assistant.
//!
//! The SDK has the entities, answers the requests of a Remote and sends it what changes (ADR 0003). A
//! [`Catalog`] belongs to one connection and gives the SDK what Home Assistant reports: the whole list
//! after connecting, then each change. The SDK finds out what is different.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::pin::Pin;
#[cfg(test)]
use std::sync::Arc;
use std::time::Duration;

use ha_client::{
    EntityState, Fields, HaClient, Key, RequestError, ShortEvent, ShortStates, Update, UsedEntities,
};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::{debug, info, warn};
use ucr_integration::hub::{EntityList, HubHandle, RefreshRequest};
use ucr_integration::supervisor::ConnectError;
use ucr_integration::{RemoteInfo, Subscribed};

use crate::display::{self, Display};
use crate::entities::{self, Commands, Offered};
use crate::voice::{ASSISTANT, Pipelines, Voice};

/// How long the first list waits for the name of the Remote, which the component of Home Assistant
/// needs. A Remote tells it right after it has connected.
const NAME_WAIT: Duration = Duration::from_secs(1);

/// How long the first list of a connection may take. Then it is asked for again.
const FIRST_LIST_LIMIT: Duration = Duration::from_secs(60);

/// How many media players are followed that no Remote uses.
const MAX_FOLLOWED: usize = 200;

/// How long Home Assistant may take to confirm that it starts or ends following them.
const FOLLOW_LIMIT: Duration = Duration::from_secs(10);

/// What Home Assistant has to know of the Remotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteView {
    /// The host name of a Remote. Empty while it is not known.
    pub(crate) name: String,
    /// The entities the Remotes use, sorted.
    pub(crate) used: Vec<String>,
    /// A Remote is subscribed to all entities: without the component, all are followed.
    all: bool,
    /// A Remote uses none so far, or all: the component has to offer it every entity.
    everything: bool,
    /// The language of the texts, as Home Assistant names it.
    language: String,
}

impl Default for RemoteView {
    fn default() -> Self {
        Self {
            name: String::new(),
            used: Vec::new(),
            all: false,
            everything: false,
            language: display::language(""),
        }
    }
}

impl RemoteView {
    /// Reads it from the connected Remotes. Without one it stays as it is.
    ///
    /// The component knows a connection by the name of one Remote: the one that is awake and
    /// connected last, since a Remote that connects again can still have its old connection. A name
    /// that this Remote has not told yet stays the one before, and so does the language. The entities are those of all, so that
    /// no Remote loses one it uses.
    pub(crate) fn update(&mut self, remotes: &[RemoteInfo]) {
        let awake = remotes.iter().rev().find(|remote| remote.awake);
        let Some(named) = awake.or(remotes.last()) else {
            return;
        };
        if let Some(name) = &named.hostname {
            self.name.clone_from(name);
        }
        if let Some(code) = named.language.as_deref().filter(|code| !code.is_empty()) {
            self.language = display::language(code);
        }
        self.set_used(remotes.iter().map(|remote| &remote.subscribed));
    }

    /// Takes what each Remote is subscribed to.
    fn set_used<'a>(&mut self, subscribed: impl IntoIterator<Item = &'a Subscribed>) {
        let mut used = BTreeSet::new();
        self.all = false;
        self.everything = false;
        for subscribed in subscribed {
            match subscribed {
                Subscribed::Only(ids) if !ids.is_empty() => used.extend(ids.iter().cloned()),
                // For all entities a Remote names none, and the component sends no changes for
                // them, as today.
                Subscribed::AllBut(_) => {
                    self.all = true;
                    self.everything = true;
                }
                // A Remote that uses nothing has not chosen its entities yet.
                _ => self.everything = true,
            }
        }
        self.used = used.into_iter().collect();
    }

    /// The entities a request to the component for the states names. For none, it gives all it has.
    fn asked(&self) -> Vec<String> {
        if self.everything {
            Vec::new()
        } else {
            self.used.clone()
        }
    }

    /// What the client follows without the component: the used entities, or all while a Remote is
    /// subscribed to all. A Remote that uses nothing adds nothing.
    pub(crate) fn followed(&self) -> UsedEntities {
        UsedEntities {
            entities: self.used.clone(),
            all: self.all,
        }
    }
}

/// What is read after the display information. More comes later in this list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Then {
    Nothing,
    /// The whole list, if something of it is not up to date.
    WhatIsOutdated,
    /// The states of the entities the Remotes use.
    States,
    /// Every entity: one that is not in the answer is gone.
    Whole,
}

/// What is read before the states. `None` if it cannot be read.
pub(crate) struct Info {
    display: Option<Display>,
    pipelines: Option<Pipelines>,
}

/// The display information and the Assist pipelines are being read.
struct Fetch {
    language: String,
    then: Then,
    info: Pin<Box<dyn Future<Output = Info> + Send>>,
}

/// A request for the states that Home Assistant has not answered yet.
struct Reading {
    key: Key,
    then: Then,
}

/// What a [`Catalog`] has waited for.
pub(crate) enum Step {
    /// The whole list is to be asked for: the Remote has not told its name, or Home Assistant has not
    /// answered.
    Overdue,
    /// The display information and the pipelines are read, or cannot be.
    Informed(Box<Info>),
}

pub(crate) struct Catalog<'a> {
    hub: HubHandle,
    commands: Commands,
    voice: Voice,
    client: HaClient,
    remote: RemoteView,
    /// Whether the states come from the component.
    component: bool,
    /// How the sensors are displayed.
    display: &'a mut Display,
    pipelines: &'a mut Pipelines,
    /// The whole list has to be read again before it is given to a Remote: it was converted with other
    /// display information, or the state of an entity has become empty.
    outdated: bool,
    fetch: Option<Fetch>,
    reading: Option<Reading>,
    /// The whole list is not asked for yet: it waits for the name of the Remote.
    awaits_name: bool,
    /// When the whole list is asked for, whatever has come until then.
    due: Option<Instant>,
    /// Whether something was read on this connection.
    started: bool,
    /// Whether this connection has given its first list.
    loaded: bool,
    /// The component has sent the entities a user chose, and no Remote has read them yet.
    chosen: bool,
    /// The entities given to the SDK on this connection, to take them back one by one.
    offered: HashMap<String, Offered>,
    /// The requests of a Remote that wait for the answer of Home Assistant.
    waiting: Vec<oneshot::Sender<()>>,
    /// The media players no Remote uses, but that can be in a group with one that is used.
    following: Option<Following>,
}

/// A subscription of Home Assistant itself. The component reports only what a Remote uses, and would
/// add these players to the entities the user has chosen for it.
struct Following {
    key: Key,
    players: Vec<String>,
    /// Their last states: an event has only what is different.
    states: ShortStates,
}

/// The connection cannot go on: the driver stops, or the client does.
fn failed(error: impl std::fmt::Display) -> ConnectError {
    ConnectError::Unreachable(error.to_string())
}

impl<'a> Catalog<'a> {
    pub(crate) fn new(
        hub: HubHandle,
        commands: Commands,
        voice: Voice,
        client: HaClient,
        remote: RemoteView,
        (display, pipelines): (&'a mut Display, &'a mut Pipelines),
    ) -> Self {
        Self {
            hub,
            commands,
            voice,
            client,
            remote,
            component: false,
            display,
            pipelines,
            outdated: false,
            fetch: None,
            reading: None,
            awaits_name: false,
            due: None,
            started: false,
            loaded: false,
            chosen: false,
            offered: HashMap::new(),
            waiting: Vec::new(),
            following: None,
        }
    }

    /// The connection can be used, or the component was found on it: reads the whole list.
    pub(crate) fn start(&mut self, component: bool) {
        self.component = component;
        if component && self.remote.name.is_empty() {
            // What is being read is not from the component. Its answer would end the wait below.
            self.reading = None;
            self.fetch = None;
            self.awaits_name = true;
            self.due = Some(Instant::now() + NAME_WAIT);
        } else {
            self.read(Then::Whole);
        }
    }

    /// Waits for the next thing to [`go_on`](Self::go_on) with. Nothing is lost if it is given up.
    pub(crate) async fn step(&mut self) -> Step {
        let due = self.due;
        let overdue = async {
            match due {
                Some(due) => tokio::time::sleep_until(due).await,
                None => std::future::pending().await,
            }
        };
        let informed = async {
            match &mut self.fetch {
                Some(fetch) => fetch.info.as_mut().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            info = informed => Step::Informed(Box::new(info)),
            () = overdue => Step::Overdue,
        }
    }

    pub(crate) async fn go_on(&mut self, step: Step) -> Result<(), ConnectError> {
        match step {
            Step::Overdue => {
                if !self.awaits_name {
                    warn!("Home Assistant has not sent its entities, asking again");
                }
                self.read(Then::Whole);
                Ok(())
            }
            Step::Informed(info) => self.informed(*info).await,
        }
    }

    /// The Remote has told its name, or uses other entities, or there is another Remote.
    pub(crate) async fn remote_changed(&mut self, remote: RemoteView) -> Result<(), ConnectError> {
        if remote == self.remote {
            return Ok(());
        }
        let renamed = remote.name != self.remote.name;
        // Whether a Remote is subscribed to all is for the subscription of the client. The component
        // would be told the same entities again.
        let changed =
            remote.used != self.remote.used || (!self.component && remote.all != self.remote.all);
        let translated = remote.language != self.remote.language;
        let known = &self.remote.used;
        let grown = remote.used.iter().any(|id| !known.contains(id));
        self.remote = remote;
        if renamed {
            let name = self.remote.name.clone();
            self.client.set_remote_name(name).await.or_else(ended)?;
        }
        if changed {
            let used = self.remote.followed();
            let sent = self.client.set_subscribed_entities(used).await;
            sent.map(drop).or_else(ended)?;
        }
        if self.component && renamed {
            self.read(Then::Whole);
        } else if self.awaits_name {
            // Everything is read soon.
        } else if self.component && grown {
            // The component has not reported a new entity so far: what is known of it can be old.
            self.read(Then::States);
        } else if translated && self.started {
            self.read(Then::Nothing);
        }
        if changed && self.loaded {
            return self.follow().await;
        }
        Ok(())
    }

    /// Asks Home Assistant for the display information, and then for this.
    fn read(&mut self, then: Then) {
        // A request that was not answered yet is replaced, and so is what it was for.
        let reading = self.reading.take().map(|reading| reading.then);
        let fetching = self.fetch.as_ref().map(|fetch| fetch.then);
        let then = then.max(reading.max(fetching).unwrap_or(Then::Nothing));
        self.started = true;
        self.awaits_name = false;
        self.due = (!self.loaded).then(|| Instant::now() + FIRST_LIST_LIMIT);
        let language = &self.remote.language;
        match &mut self.fetch {
            Some(fetch) if fetch.language == *language => fetch.then = then,
            fetch => {
                let (client, asked) = (self.client.clone(), language.clone());
                let info = async move {
                    let pipelines = Pipelines::read(client.clone());
                    let display = Display::read(client, asked);
                    let (display, pipelines) = tokio::join!(display, pipelines);
                    Info { display, pipelines }
                };
                *fetch = Some(Fetch {
                    language: language.clone(),
                    then,
                    info: Box::pin(info),
                });
            }
        }
    }

    /// The display information is there: asks for the states.
    async fn informed(&mut self, info: Info) -> Result<(), ConnectError> {
        let Some(fetch) = self.fetch.take() else {
            return Ok(());
        };
        let Info { display, pipelines } = info;
        if let Some(pipelines) = pipelines
            && pipelines != *self.pipelines
        {
            *self.pipelines = pipelines;
            // Before that, it is in the first list.
            if self.loaded {
                self.assistant_changed().await?;
            }
        }
        if let Some(display) = display {
            self.commands.set_registry(display.players());
            if display != *self.display {
                *self.display = display;
                self.outdated = true;
            }
        }
        let then = match fetch.then {
            Then::Nothing => return Ok(()),
            Then::WhatIsOutdated if self.outdated => Then::Whole,
            Then::WhatIsOutdated => {
                self.up_to_date();
                return Ok(());
            }
            then => then,
        };
        let key = self.client.new_key();
        self.reading = Some(Reading { key, then });
        let entities = self.remote.asked();
        self.client.get_states(key, entities).await.or_else(ended)
    }

    /// The pipelines have changed: offers the voice assistant with them, or takes it back.
    async fn assistant_changed(&mut self) -> Result<(), ConnectError> {
        let mut list = self.hub.entity_list();
        self.put_assistant(&mut list);
        if !list.is_empty() {
            return list.apply().await.map_err(failed);
        }
        match self.offered.remove(ASSISTANT) {
            Some(offered) => offered.remove().await.map_err(failed),
            None => Ok(()),
        }
    }

    fn put_assistant(&mut self, list: &mut EntityList) {
        let Some(assistant) = self.pipelines.entity(self.voice.name()) else {
            return;
        };
        match list.put_voice_assistant(assistant, self.voice.clone()) {
            Ok(offered) => {
                let offered = Offered::VoiceAssistant(offered);
                self.offered.insert(ASSISTANT.to_owned(), offered);
            }
            Err(error) => warn!(%error, "the voice assistant cannot be offered"),
        }
    }

    /// Tells the requests of a Remote that wait.
    fn up_to_date(&mut self) {
        for done in self.waiting.drain(..) {
            // An error means that nobody waits any more.
            let _ = done.send(());
        }
    }

    /// A Remote asks for the entities or their states. `done` is told when they are up to date.
    ///
    /// Without the component the changes have been reported: only the display information
    /// is read, and what is known to be outdated. The component reports only the entities the Remote uses, so it is asked again, as for
    /// each request today.
    pub(crate) fn refresh(&mut self, what: RefreshRequest, done: oneshot::Sender<()>) {
        let available = what == RefreshRequest::AvailableEntities;
        if available && std::mem::take(&mut self.chosen) {
            let _ = done.send(());
            return;
        }
        // Nobody waits any more for an answer that has not come in time.
        self.waiting.retain(|done| !done.is_closed());
        self.waiting.push(done);
        if self.awaits_name {
            return;
        }
        self.read(match self.component {
            false => Then::WhatIsOutdated,
            true if available => Then::Whole,
            // The states are only those the Remote uses and those chosen for it. The others stay
            // offered: a user may be choosing from them.
            true => Then::States,
        });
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
        let whole = reading.then == Then::Whole || !self.loaded;
        if whole {
            self.outdated = false;
            self.offered.clear();
        }
        let mut list = self.list(&states);
        if whole {
            self.put_assistant(&mut list);
        }
        let (read, offered) = (states.len(), list.len());
        if whole {
            let entities = &self.offered;
            // They are read later. Until then what is known of them holds, also after a standby.
            let others: HashSet<String> = self.others().into_iter().collect();
            let known = |id: &str| entities.contains_key(id) || others.contains(id);
            self.commands.retain(known);
            list.replace_all().await.map_err(failed)?;
            info!(read, offered, "the entities of Home Assistant are loaded");
        } else {
            list.apply().await.map_err(failed)?;
            debug!(read, offered, "the states of Home Assistant are read");
        }
        self.loaded = true;
        self.due = None;
        self.report_groups().await?;
        self.up_to_date();
        self.follow().await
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
        self.report_groups().await
    }

    /// An entity is new, or its state or anything else about it has changed.
    pub(crate) async fn changed(&mut self, entity: EntityState) -> Result<(), ConnectError> {
        // Before the first list, every change is in that list.
        if !self.loaded {
            return Ok(());
        }
        // A Remote is told with its next request, as by the released driver.
        if entity.state.is_empty() {
            self.outdated = true;
            return Ok(());
        }
        let list = self.list(std::slice::from_ref(&entity));
        if list.is_empty() {
            return Ok(());
        }
        list.apply().await.map_err(failed)?;
        if !entity.entity_id.starts_with("media_player.") {
            return Ok(());
        }
        self.report_groups().await
    }

    /// An entity is gone, or has another identifier now.
    pub(crate) async fn removed(&mut self, entity_id: &str) -> Result<(), ConnectError> {
        let Some(offered) = self.offered.remove(entity_id) else {
            return Ok(());
        };
        info!(entity_id, "the entity was removed from Home Assistant");
        self.commands.retain(|id| id != entity_id);
        offered.remove().await.map_err(failed)?;
        self.report_groups().await
    }

    /// Sends what has changed for the media players in a group with one that has changed.
    async fn report_groups(&mut self) -> Result<(), ConnectError> {
        for (id, update) in self.commands.group_changes() {
            if let Some(Offered::MediaPlayer(player)) = self.offered.get(&id) {
                player.update(update).await.map_err(failed)?;
            }
        }
        Ok(())
    }

    /// The media players no Remote uses, whose states are needed for one that is used. Without the
    /// component every state is reported.
    fn others(&self) -> Vec<String> {
        if !self.component {
            return Vec::new();
        }
        self.commands.other_players(&self.remote.used)
    }

    /// Follows the players that are needed now.
    async fn follow(&mut self) -> Result<(), ConnectError> {
        let mut players = self.others();
        let following = self.following.as_ref();
        let followed = following.map_or(&[][..], |following| &following.players);
        if players.len() > MAX_FOLLOWED {
            players.truncate(MAX_FOLLOWED);
            if players != followed {
                warn!("too many media players: only {MAX_FOLLOWED} are known for groups");
            }
        }
        if players == followed {
            return Ok(());
        }
        if let Some(before) = self.following.take() {
            let client = self.client.clone();
            // The answer is of no interest, and the events go on meanwhile.
            tokio::spawn(async move { client.unsubscribe(before.key, FOLLOW_LIMIT).await });
        }
        if players.is_empty() {
            return Ok(());
        }
        debug!(
            players = players.len(),
            "following media players for groups"
        );
        let key = self.client.new_key();
        let mut fields = Fields::new();
        fields.insert("entity_ids".into(), players.clone().into());
        self.following = Some(Following {
            key,
            players,
            states: ShortStates::default(),
        });
        let sent = self
            .client
            .subscribe(key, "subscribe_entities", fields, FOLLOW_LIMIT);
        sent.await.or_else(ended)
    }

    /// Something happened with a subscription. Says whether it was the one for the followed players.
    pub(crate) async fn followed(&mut self, key: Key, what: &Update) -> Result<bool, ConnectError> {
        let following = self.following.as_mut();
        let Some(following) = following.filter(|following| following.key == key) else {
            return Ok(false);
        };
        match what {
            Update::Started => {}
            Update::Refused(error) => {
                warn!(%error, "the media players no Remote uses are not known for groups");
            }
            Update::Event(event) => {
                let ShortEvent {
                    changed, removed, ..
                } = following.states.take(event);
                let states: Vec<_> = changed.into_iter().map(|change| change.entity).collect();
                self.commands.learn_players(&states);
                if !removed.is_empty() {
                    self.commands
                        .retain(|id| !removed.iter().any(|removed| removed == id));
                }
                self.report_groups().await?;
            }
        }
        Ok(true)
    }

    /// The entities that are offered of these.
    fn list(&mut self, states: &[EntityState]) -> EntityList {
        self.commands.learn_players(states);
        let mut list = self.hub.entity_list();
        for state in states {
            match entities::put(&mut list, state, &self.commands, self.display) {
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
            ..RemoteView::default()
        }
    }

    fn ids(ids: &[&str]) -> Arc<BTreeSet<String>> {
        Arc::new(ids.iter().map(|id| (*id).to_owned()).collect())
    }

    /// What is known of Remotes that are subscribed to these.
    fn subscribed(remotes: &[Subscribed]) -> RemoteView {
        let mut view = RemoteView::default();
        view.set_used(remotes);
        view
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

    #[test]
    fn the_entities_of_all_remotes_are_followed_each_once() {
        let remotes = [
            Subscribed::Only(ids(&["switch.b", "light.a"])),
            Subscribed::Only(ids(&["light.a", "assist"])),
        ];
        let view = subscribed(&remotes);
        let expected = ["assist", "light.a", "switch.b"].map(str::to_owned);
        assert_eq!(view.followed(), UsedEntities::from(expected.to_vec()));
        assert_eq!(view.asked(), expected);
    }

    #[test]
    fn a_remote_that_uses_nothing_adds_nothing_to_what_is_followed() {
        let nothing = subscribed(&[Subscribed::Only(ids(&[]))]);
        assert_eq!(nothing.followed(), UsedEntities::default());

        let remotes = [
            Subscribed::Only(ids(&["light.a"])),
            Subscribed::Only(ids(&[])),
        ];
        let view = subscribed(&remotes);
        assert_eq!(view.followed(), vec!["light.a".to_owned()].into());
        // The component gives every entity to choose from, for a request that names none.
        assert_eq!(view.asked(), [""; 0]);
    }

    #[test]
    fn a_remote_that_subscribed_to_all_makes_all_followed() {
        let remotes = [
            Subscribed::Only(ids(&["light.a"])),
            Subscribed::AllBut(ids(&["switch.b"])),
        ];
        let view = subscribed(&remotes);
        let followed = view.followed();
        assert!(followed.all);
        assert_eq!(followed.entities, ["light.a"]);
        // For the component it is as a Remote that uses nothing.
        assert_eq!(view.asked(), [""; 0]);
    }

    #[test]
    fn a_remote_that_leaves_takes_its_subscription_to_all_with_it() {
        let mut view = subscribed(&[Subscribed::AllBut(ids(&[]))]);
        assert!(view.followed().all);
        view.set_used(&[Subscribed::Only(ids(&["light.a"]))]);
        assert_eq!(view.followed(), vec!["light.a".to_owned()].into());
        assert_eq!(view.asked(), ["light.a"]);
    }
}
