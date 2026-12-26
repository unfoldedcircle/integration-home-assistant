// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities of Home Assistant as entities of a Remote: one module for each entity type, with
//! what it offers, the attributes it has and the services its commands call.

mod button;
mod climate;
mod color;
mod cover;
mod groups;
mod light;
mod media;
mod media_player;
mod number;
mod remote;
mod select;
mod sensor;
mod switch;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ha_client::{EntityState, Fields, HaClient};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::sync::{OwnedMutexGuard, Semaphore, watch};
use tokio::task::JoinSet;
use tokio::time::Instant;
use tracing::{error, info, warn};
use ucr_integration::Error;
use ucr_integration::entity::{
    Button, Climate, CommandError, Cover, Entity, EntityHandle, Light, MediaPlayer,
    MediaPlayerUpdate, NoCommands, Number, Remote, Select, Sensor, Switch, VoiceAssistant,
};
use ucr_integration::hub::EntityList;
use url::Url;

use crate::clock::Clock;
use crate::display::Display;
pub(crate) use groups::Registered;
use groups::{Call, Groups, Level, Steps};
use light::ColorTempRange;
use media_player::NoText;

/// How long a call of a service that another one waits for may take.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// How many commands for the groups of an integration wait for the one that is carried out.
const MAX_WAITING: usize = 8;

/// Why an entity of a supported domain is not offered. The text is for the log.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LeftOut(String);

impl std::fmt::Display for LeftOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Error> for LeftOut {
    fn from(error: Error) -> Self {
        Self(error.to_string())
    }
}

/// An entity the driver has offered.
#[derive(Debug, Clone)]
pub(crate) enum Offered {
    Button(EntityHandle<Button>),
    Climate(EntityHandle<Climate>),
    Cover(EntityHandle<Cover>),
    Light(EntityHandle<Light>),
    MediaPlayer(EntityHandle<MediaPlayer>),
    Number(EntityHandle<Number>),
    Remote(EntityHandle<Remote>),
    Select(EntityHandle<Select>),
    Sensor(EntityHandle<Sensor>),
    Switch(EntityHandle<Switch>),
    VoiceAssistant(EntityHandle<VoiceAssistant>),
}

impl Offered {
    /// Takes it back: a Remote that uses it shows it as unavailable.
    pub(crate) async fn remove(&self) -> Result<(), Error> {
        match self {
            Self::Button(entity) => entity.remove().await,
            Self::Climate(entity) => entity.remove().await,
            Self::Cover(entity) => entity.remove().await,
            Self::Light(entity) => entity.remove().await,
            Self::MediaPlayer(entity) => entity.remove().await,
            Self::Number(entity) => entity.remove().await,
            Self::Remote(entity) => entity.remove().await,
            Self::Select(entity) => entity.remove().await,
            Self::Sensor(entity) => entity.remove().await,
            Self::Switch(entity) => entity.remove().await,
            Self::VoiceAssistant(entity) => entity.remove().await,
        }
    }
}

/// Puts an entity of Home Assistant into the list. `None` if its domain is not offered.
///
/// # Errors
///
/// [`LeftOut`] if it cannot be converted
pub(crate) fn put(
    list: &mut EntityList,
    entity: &EntityState,
    commands: &Commands,
    display: &Display,
) -> Result<Option<Offered>, LeftOut> {
    let (domain, _) = split(&entity.entity_id);
    let commands = commands.clone();
    let offered = match domain {
        "button" | "input_button" | "scene" | "script" => {
            Offered::Button(list.put(button::convert(entity), button::Handler(commands))?)
        }
        "climate" => {
            Offered::Climate(list.put(climate::convert(entity), climate::Handler(commands))?)
        }
        "cover" => Offered::Cover(list.put(cover::convert(entity)?, cover::Handler(commands))?),
        "light" => {
            commands.keep_color_temp_range(entity);
            Offered::Light(list.put(light::convert(entity)?, light::Handler(commands))?)
        }
        "media_player" => {
            let player = commands.convert_media_player(entity)?;
            // Always with its browser: the SDK keeps the first handler, and a player can support
            // browsing later.
            let handler = media_player::Handler {
                commands,
                entity_id: entity.entity_id.clone(),
            };
            Offered::MediaPlayer(list.put_media_player(player, handler)?)
        }
        "number" | "input_number" | "counter" => {
            let (number, known) = number::convert(entity);
            commands.keep_number(&entity.entity_id, known);
            Offered::Number(list.put(number, number::Handler(commands))?)
        }
        "remote" => Offered::Remote(list.put(remote::convert(entity)?, remote::Handler(commands))?),
        "select" | "input_select" => {
            Offered::Select(list.put(select::convert(entity), select::Handler(commands))?)
        }
        "sensor" | "binary_sensor" => {
            Offered::Sensor(list.put(sensor::convert(entity, display), NoCommands)?)
        }
        "switch" | "input_boolean" => {
            Offered::Switch(list.put(switch::convert(entity)?, switch::Handler(commands))?)
        }
        _ => return Ok(None),
    };
    Ok(Some(offered))
}

/// The domain of an entity and its name in it.
fn split(entity_id: &str) -> (&str, &str) {
    entity_id.split_once('.').unwrap_or((entity_id, ""))
}

/// The name for the user: the one in Home Assistant, or else the identifier.
fn name(entity: &EntityState) -> &str {
    let name = entity.attributes.get("friendly_name");
    name.and_then(Value::as_str).unwrap_or(&entity.entity_id)
}

/// An attribute that is a text.
fn text<'a>(attributes: &'a Fields, key: &str) -> Option<&'a str> {
    attributes.get(key).and_then(Value::as_str)
}

/// The bits that say what an entity supports. 0 if they are not given.
fn supported_features(attributes: &Fields) -> u64 {
    let features = attributes.get("supported_features");
    features.and_then(Value::as_u64).unwrap_or_default()
}

/// What is kept of the entities from one change to the next, and from one connection to the next. A
/// command needs some of it: the handler of an entity is the one of the first list that had it.
#[derive(Debug, Default)]
struct Kept {
    /// The colour temperatures of each light that has a range.
    color_temp_ranges: HashMap<String, ColorTempRange>,
    numbers: HashMap<String, number::Known>,
    /// The address of Home Assistant for images, such as `http://homeassistant.local:8123`.
    server: String,
    clock: Clock,
    groups: Groups,
    /// The entities and their attributes that were logged because they are no text.
    no_texts: HashSet<(String, &'static str)>,
}

impl Kept {
    /// Once, and not every time. It is an error of the integration in Home Assistant.
    fn warn_of_no_texts(&mut self, entity_id: &str, no_texts: impl IntoIterator<Item = NoText>) {
        for NoText { attribute, kind } in no_texts {
            if self.no_texts.insert((entity_id.to_owned(), attribute)) {
                warn!(
                    entity_id,
                    attribute, "Home Assistant gives {kind} instead of a text"
                );
            }
        }
    }
}

/// The way of a command to Home Assistant, over the connection of the moment. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct Commands {
    client: Arc<watch::Receiver<Option<HaClient>>>,
    kept: Arc<Mutex<Kept>>,
    /// The turns to change groups, by integration.
    turns: Arc<Mutex<HashMap<String, Turns>>>,
}

/// The groups of an integration are changed by one command at a time.
#[derive(Debug, Clone)]
struct Turns {
    waiting: Arc<Semaphore>,
    running: Arc<tokio::sync::Mutex<()>>,
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            waiting: Arc::new(Semaphore::new(MAX_WAITING)),
            running: Arc::default(),
        }
    }
}

impl Commands {
    /// `client` has the client of the connection while there is one that can be used.
    pub(crate) fn new(client: watch::Receiver<Option<HaClient>>) -> Self {
        Self {
            client: Arc::new(client),
            kept: Arc::default(),
            turns: Arc::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep_color_temp_range(&self, light: &EntityState) {
        let ranges = &mut self.kept().color_temp_ranges;
        match ColorTempRange::read(&light.attributes) {
            Some(range) => ranges.insert(light.entity_id.clone(), range),
            None => ranges.remove(&light.entity_id),
        };
    }

    fn color_temp_range(&self, entity_id: &str) -> Option<ColorTempRange> {
        self.kept().color_temp_ranges.get(entity_id).copied()
    }

    fn keep_number(&self, entity_id: &str, mut number: number::Known) {
        let numbers = &mut self.kept().numbers;
        if let Some(before) = numbers.get(entity_id) {
            number.follows(before, Instant::now());
        }
        numbers.insert(entity_id.to_owned(), number);
    }

    /// The address of the Home Assistant that the connections from now on are for.
    pub(crate) fn set_server(&self, address: &Url) {
        self.kept().server = media::server(address);
    }

    /// The address of Home Assistant for what a Remote loads itself.
    pub(crate) fn server(&self) -> String {
        self.kept().server.clone()
    }

    /// An event has arrived that Home Assistant fired at this time of its clock.
    pub(crate) fn learn_clock(&self, fired: OffsetDateTime) {
        self.kept().clock.learn(fired, OffsetDateTime::now_utc());
    }

    fn convert_media_player(&self, entity: &EntityState) -> Result<Entity<MediaPlayer>, LeftOut> {
        let kept = &mut *self.kept();
        let now = OffsetDateTime::now_utc();
        kept.groups.learn(entity);
        let known = (&mut kept.clock, &mut kept.groups);
        let (player, no_texts) = media_player::convert(entity, &kept.server, known, now)?;
        kept.warn_of_no_texts(&entity.entity_id, no_texts);
        Ok(player)
    }

    /// Something of a media player should be a text and is none.
    fn warn_of_no_texts(&self, entity_id: &str, no_texts: impl IntoIterator<Item = NoText>) {
        self.kept().warn_of_no_texts(entity_id, no_texts);
    }

    /// Forgets what is only needed for entities that are offered.
    pub(crate) fn retain(&self, offered: impl Fn(&str) -> bool) {
        let mut kept = self.kept();
        kept.color_temp_ranges.retain(|id, _| offered(id));
        kept.numbers.retain(|id, _| offered(id));
        kept.groups.retain(&offered);
        kept.clock.retain(offered);
    }

    /// Takes the media players of these before they are converted: what one reports of its group
    /// depends on the others.
    pub(crate) fn learn_players<'a>(&self, states: impl IntoIterator<Item = &'a EntityState>) {
        let groups = &mut self.kept().groups;
        for state in states {
            groups.learn(state);
        }
    }

    /// The media players in the entity registry.
    pub(crate) fn set_registry(&self, players: &HashMap<String, Registered>) {
        self.kept().groups.set_registry(players.clone());
    }

    /// The media players to follow for those the Remotes use, sorted.
    pub(crate) fn other_players(&self, used: &[String]) -> Vec<String> {
        self.kept().groups.others(used)
    }

    /// What has changed of the groups since the media players were reported.
    pub(crate) fn group_changes(&self) -> Vec<(String, MediaPlayerUpdate)> {
        self.kept().groups.changes()
    }

    /// The client of a connection, once there is one. `None` if there is none in this time.
    pub(crate) async fn connected(&self, limit: Duration) -> Option<HaClient> {
        let mut client = watch::Receiver::clone(&self.client);
        let connected = client.wait_for(Option::is_some);
        let client = tokio::time::timeout(limit, connected).await.ok()?.ok()?;
        client.clone()
    }

    /// The client of the connection of the moment.
    fn client(&self) -> Result<HaClient, CommandError> {
        let missing = || CommandError::ServiceUnavailable("Home Assistant is not connected".into());
        self.client.borrow().clone().ok_or_else(missing)
    }

    /// Calls a service of the domain of the entity, for the entity. It does not wait for what
    /// Home Assistant makes of it.
    async fn call(
        &self,
        entity_id: &str,
        service: &str,
        data: Option<Fields>,
    ) -> Result<(), CommandError> {
        let client = self.client()?;
        info!("Calling {entity_id} service '{service}'");
        let (domain, _) = split(entity_id);
        let sent = client.call_service(domain, service, entity_id, data).await;
        sent.map_err(|error| CommandError::ServiceUnavailable(error.to_string()))
    }
}

/// Commands for a group of media players. They call services of other entities, too, and some calls
/// wait for the answers to those before.
impl Commands {
    /// Changes groups, or moves a playback, with the calls that `plan` finds. It is answered when the
    /// calls begin.
    async fn change_groups(
        &self,
        entity_id: &str,
        plan: impl Fn(&Groups) -> Result<Steps, CommandError>,
    ) -> Result<(), CommandError> {
        // What is wrong with the command does not have to wait.
        let system = {
            let groups = &self.kept().groups;
            plan(groups)?;
            groups.system(entity_id)
        };
        let turn = self.turn(system).await?;
        // Of the groups as they are now.
        let steps = plan(&self.kept().groups)?;
        let client = self.client()?;
        tokio::spawn(async move {
            for step in steps {
                call_all(&client, step).await;
            }
            drop(turn);
        });
        Ok(())
    }

    async fn turn(&self, system: String) -> Result<OwnedMutexGuard<()>, CommandError> {
        let turns = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            turns.entry(system).or_default().clone()
        };
        let busy = |_| CommandError::ServiceUnavailable("other groups are being changed".into());
        let _waiting = turns.waiting.try_acquire().map_err(busy)?;
        Ok(turns.running.clone().lock_owned().await)
    }

    /// Mutes the group of a player or unmutes it. `None` changes its state.
    fn mute_group(&self, entity_id: &str, mute: Option<bool>) -> Result<(), CommandError> {
        let steps = self.kept().groups.mute(entity_id, mute)?;
        let client = self.client()?;
        tokio::spawn(async move {
            for step in steps {
                call_all(&client, step).await;
            }
        });
        Ok(())
    }

    /// Changes the volume of the group of a player. While the calls of the change before are on their
    /// way, only the newest level is kept.
    fn change_group_volume(&self, entity_id: &str, level: Level) -> Result<(), CommandError> {
        let client = self.client()?;
        let now = Instant::now();
        let started = self.kept().groups.change_volume(entity_id, level, now)?;
        let Some(leader) = started else {
            return Ok(());
        };
        let commands = self.clone();
        tokio::spawn(async move {
            loop {
                let calls = commands.kept().groups.volume_calls(&leader);
                call_all(&client, calls).await;
                let now = Instant::now();
                if !commands.kept().groups.volume_sent(&leader, now) {
                    break;
                }
            }
        });
        Ok(())
    }

    /// A player has got a volume of its own.
    fn volume_changed(&self, entity_id: &str) {
        self.kept().groups.forget_volume(entity_id);
    }
}

/// Makes the calls at the same time, and waits for the answers to all of them.
async fn call_all(client: &HaClient, calls: Vec<Call>) {
    let mut answers = JoinSet::new();
    for call in calls {
        let client = client.clone();
        answers.spawn(async move {
            let Call {
                domain,
                service,
                entity_id,
                data,
            } = call;
            info!("Calling {entity_id} service '{domain}.{service}'");
            let mut fields = Fields::new();
            fields.insert("domain".into(), domain.into());
            fields.insert("service".into(), service.into());
            fields.insert("target".into(), json!({"entity_id": entity_id}));
            if !data.is_null() {
                fields.insert("service_data".into(), data);
            }
            let answer = client.request("call_service", fields, ANSWER_LIMIT).await;
            if let Err(error) = answer {
                error!(entity_id, service, %error, "Home Assistant has not changed the group");
            }
        });
    }
    while answers.join_next().await.is_some() {}
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    /// A state as Home Assistant sends it.
    pub(crate) fn state(entity_id: &str, state: &str, attributes: Value) -> EntityState {
        let Value::Object(attributes) = attributes else {
            panic!("no attributes: {attributes}");
        };
        EntityState {
            entity_id: entity_id.to_owned(),
            state: state.to_owned(),
            attributes,
        }
    }

    /// Keeps the log records of a test as texts.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<String>>>);

    impl tracing::field::Visit for Log {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            let mut records = self.0.lock().expect("the records");
            let record = records.last_mut().expect("a record");
            record.push_str(&format!(" {field}={value:?}"));
        }
    }

    impl tracing::Subscriber for Log {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            let level = event.metadata().level().to_string();
            self.0.lock().expect("the records").push(level);
            event.record(&mut self.clone());
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }

    #[test]
    fn a_number_instead_of_a_text_is_logged_once_without_its_value() {
        let commands = Commands::new(watch::channel(None).1);
        let log = Log::default();
        tracing::subscriber::with_default(log.clone(), || {
            for title in [1984, 1985] {
                for id in ["media_player.a", "media_player.b"] {
                    let given = json!({"media_title": title, "source_list": ["TV", 1986, 1987]});
                    let player = commands.convert_media_player(&state(id, "playing", given));
                    player.expect("a player");
                }
                // Gone and back again: still once.
                commands.retain(|_| false);
            }
        });
        let records = log.0.lock().expect("the records").clone();
        assert_eq!(records.len(), 4, "{records:?}");
        for (record, (id, attribute)) in records.iter().zip([
            ("media_player.a", "media_title"),
            ("media_player.a", "source_list"),
            ("media_player.b", "media_title"),
            ("media_player.b", "source_list"),
        ]) {
            assert!(record.starts_with("WARN"), "{record}");
            for part in [id, attribute, "a number"] {
                assert!(record.contains(part), "{record}");
            }
            assert!(!record.contains("198"), "{record}");
        }
    }

    #[test]
    fn what_is_known_of_the_clock_outlives_the_players() {
        let commands = Commands::new(watch::channel(None).1);
        let given = json!({"media_position_updated_at": "2026-01-02T03:04:05+00:00"});
        let player = state("media_player.a", "playing", given);
        let time = || {
            commands.convert_media_player(&player).expect("a player");
            let mut kept = commands.kept();
            let now = OffsetDateTime::now_utc();
            kept.clock
                .convert("media_player.a", "2026-01-02T03:04:05+00:00", now)
        };
        assert_eq!(time(), "2026-01-02T03:04:05+00:00");
        commands.learn_clock(OffsetDateTime::now_utc() - time::Duration::HOUR);
        let converted = time();
        assert!(converted.starts_with("2026-01-02T04:04:05"), "{converted}");
        commands.retain(|_| false);
        let converted = time();
        assert!(converted.starts_with("2026-01-02T04:04:05"), "{converted}");
    }

    #[test]
    fn the_name_is_the_friendly_name_or_the_identifier() {
        let named = state("switch.a", "on", json!({"friendly_name": "Küche Decke"}));
        assert_eq!(name(&named), "Küche Decke");
        for without in [json!({}), json!({"friendly_name": 5})] {
            assert_eq!(name(&state("switch.a", "on", without)), "switch.a");
        }
    }
}
