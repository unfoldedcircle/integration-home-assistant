// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities of Home Assistant as entities of a Remote: one module for each entity type, with
//! what it offers, the attributes it has and the services its commands call.

mod button;
mod climate;
mod color;
mod cover;
mod light;
mod number;
mod remote;
mod select;
mod sensor;
mod switch;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ha_client::{EntityState, Fields, HaClient};
use serde_json::Value;
use tokio::sync::watch;
use tokio::time::Instant;
use tracing::info;
use ucr_integration::Error;
use ucr_integration::entity::{
    Button, Climate, CommandError, Cover, EntityHandle, Light, NoCommands, Number, Remote, Select,
    Sensor, Switch,
};
use ucr_integration::hub::EntityList;

use crate::display::Display;
use light::ColorTempRange;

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
    Number(EntityHandle<Number>),
    Remote(EntityHandle<Remote>),
    Select(EntityHandle<Select>),
    Sensor(EntityHandle<Sensor>),
    Switch(EntityHandle<Switch>),
}

impl Offered {
    /// Takes it back: a Remote that uses it shows it as unavailable.
    pub(crate) async fn remove(&self) -> Result<(), Error> {
        match self {
            Self::Button(entity) => entity.remove().await,
            Self::Climate(entity) => entity.remove().await,
            Self::Cover(entity) => entity.remove().await,
            Self::Light(entity) => entity.remove().await,
            Self::Number(entity) => entity.remove().await,
            Self::Remote(entity) => entity.remove().await,
            Self::Select(entity) => entity.remove().await,
            Self::Sensor(entity) => entity.remove().await,
            Self::Switch(entity) => entity.remove().await,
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

/// What a command needs to know of its entity. The handler of an entity is the one of the first list
/// that had it, so it is kept here.
#[derive(Debug, Default)]
struct Kept {
    /// The colour temperatures of each light that has a range.
    color_temp_ranges: HashMap<String, ColorTempRange>,
    numbers: HashMap<String, number::Known>,
}

/// The way of a command to Home Assistant, over the connection of the moment. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct Commands {
    client: Arc<watch::Receiver<Option<HaClient>>>,
    kept: Arc<Mutex<Kept>>,
}

impl Commands {
    /// `client` has the client of the connection while there is one that can be used.
    pub(crate) fn new(client: watch::Receiver<Option<HaClient>>) -> Self {
        Self {
            client: Arc::new(client),
            kept: Arc::default(),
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

    /// Forgets what is only needed for entities that are offered.
    pub(crate) fn retain(&self, offered: impl Fn(&str) -> bool) {
        let mut kept = self.kept();
        kept.color_temp_ranges.retain(|id, _| offered(id));
        kept.numbers.retain(|id, _| offered(id));
    }

    /// Calls a service of the domain of the entity, for the entity. It does not wait for what
    /// Home Assistant makes of it.
    async fn call(
        &self,
        entity_id: &str,
        service: &str,
        data: Option<Fields>,
    ) -> Result<(), CommandError> {
        let client = self.client.borrow().clone();
        let missing = || CommandError::ServiceUnavailable("Home Assistant is not connected".into());
        let client = client.ok_or_else(missing)?;
        info!("Calling {entity_id} service '{service}'");
        let (domain, _) = split(entity_id);
        let sent = client.call_service(domain, service, entity_id, data).await;
        sent.map_err(|error| CommandError::ServiceUnavailable(error.to_string()))
    }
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

    #[test]
    fn the_name_is_the_friendly_name_or_the_identifier() {
        let named = state("switch.a", "on", json!({"friendly_name": "Küche Decke"}));
        assert_eq!(name(&named), "Küche Decke");
        for without in [json!({}), json!({"friendly_name": 5})] {
            assert_eq!(name(&state("switch.a", "on", without)), "switch.a");
        }
    }
}
