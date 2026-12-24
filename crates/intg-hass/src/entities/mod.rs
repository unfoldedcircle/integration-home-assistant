// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities of Home Assistant as entities of a Remote: one module for each entity type, with
//! what it offers, the attributes it has and the services its commands call.

mod button;
mod switch;

use std::sync::Arc;

use ha_client::{EntityState, Fields, HaClient};
use serde_json::Value;
use tokio::sync::watch;
use tracing::info;
use ucr_integration::Error;
use ucr_integration::entity::{Button, CommandError, EntityHandle, Switch};
use ucr_integration::hub::EntityList;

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
    Switch(EntityHandle<Switch>),
}

impl Offered {
    /// Takes it back: a Remote that uses it shows it as unavailable.
    pub(crate) async fn remove(&self) -> Result<(), Error> {
        match self {
            Self::Button(entity) => entity.remove().await,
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
) -> Result<Option<Offered>, LeftOut> {
    let (domain, _) = split(&entity.entity_id);
    let commands = commands.clone();
    let offered = match domain {
        "button" | "input_button" | "scene" | "script" => {
            Offered::Button(list.put(button::convert(entity), button::Handler(commands))?)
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

/// The way of a command to Home Assistant, over the connection of the moment. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct Commands(Arc<watch::Receiver<Option<HaClient>>>);

impl Commands {
    /// `client` has the client of the connection while there is one that can be used.
    pub(crate) fn new(client: watch::Receiver<Option<HaClient>>) -> Self {
        Self(Arc::new(client))
    }

    /// Calls a service of the domain of the entity, for the entity. It does not wait for what
    /// Home Assistant makes of it.
    async fn call(
        &self,
        entity_id: &str,
        service: &str,
        data: Option<Fields>,
    ) -> Result<(), CommandError> {
        let client = self.0.borrow().clone();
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
