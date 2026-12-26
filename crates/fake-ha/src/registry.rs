// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entity registry in the form for a display, and the translations.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::FakeHa;
use crate::schema::{Kind, check, texts};
use crate::server::State;

/// The messages this module answers.
pub(crate) const MESSAGES: &[&str] = &[
    "config/entity_registry/list_for_display",
    "frontend/get_translations",
];

/// The registry and the translations.
#[derive(Debug, Default)]
pub(crate) struct Registry {
    entries: BTreeMap<String, Value>,
    /// By language, then by key.
    translations: BTreeMap<String, BTreeMap<String, String>>,
}

/// An entity in the registry of Home Assistant. Not every entity with a state has an entry.
#[derive(Debug, Clone, PartialEq)]
pub struct RegistryEntry {
    entity_id: String,
    platform: String,
    precision: Option<u32>,
    translation_key: Option<String>,
    hidden: bool,
}

impl RegistryEntry {
    /// An entity of this integration, the platform in the words of Home Assistant.
    pub fn new(entity_id: impl Into<String>, platform: impl Into<String>) -> Self {
        Self {
            entity_id: entity_id.into(),
            platform: platform.into(),
            precision: None,
            translation_key: None,
            hidden: false,
        }
    }

    /// How many decimals of the state are shown.
    #[must_use]
    pub fn precision(mut self, decimals: u32) -> Self {
        self.precision = Some(decimals);
        self
    }

    /// The key under which the integration has translations for this entity.
    #[must_use]
    pub fn translation_key(mut self, key: impl Into<String>) -> Self {
        self.translation_key = Some(key.into());
        self
    }

    /// The user has hidden it.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    fn for_display(&self) -> Value {
        let mut entry = json!({"ei": self.entity_id, "lb": [], "pl": self.platform});
        if let Some(precision) = self.precision {
            entry["dp"] = precision.into();
        }
        if let Some(key) = &self.translation_key {
            entry["tk"] = key.as_str().into();
        }
        if self.hidden {
            entry["hb"] = true.into();
        }
        entry
    }
}

/// What a test sets in the registry.
impl FakeHa {
    /// Adds an entity to the registry, or changes its entry.
    pub fn register(&self, entry: &RegistryEntry) {
        let display = entry.for_display();
        self.state()
            .registry
            .entries
            .insert(entry.entity_id.clone(), display);
    }

    /// Adds a text of a language, with its full key such as
    /// `component.sensor.entity_component.battery.state.low`. A language without a text for a key
    /// gets the one of `en`.
    pub fn translate(&self, language: &str, key: &str, text: &str) {
        self.state()
            .registry
            .translations
            .entry(language.to_owned())
            .or_default()
            .insert(key.to_owned(), text.to_owned());
    }
}

impl State {
    pub(crate) fn registry_message(
        &mut self,
        connection: usize,
        id: u64,
        kind: &str,
        message: &Value,
    ) -> Result<(), String> {
        if kind == "frontend/get_translations" {
            check(
                message,
                &[("language", Kind::Text), ("category", Kind::Text)],
                &[("integration", Kind::Texts), ("config_flow", Kind::Flag)],
            )?;
            let resources = self.registry.resources(message);
            self.result(connection, id, &json!({"resources": resources}));
        } else {
            check(message, &[], &[("entity_ids", Kind::Texts)])?;
            let only = texts(&message["entity_ids"]);
            let entries = self.registry.entries.iter();
            let entries = entries.filter(|(entity, _)| only.is_empty() || only.contains(entity));
            let entries: Vec<&Value> = entries.map(|(_, entry)| entry).collect();
            let categories = json!({"0": "config", "1": "diagnostic"});
            let list = json!({"entity_categories": categories, "entities": entries});
            self.result(connection, id, &list);
        }
        Ok(())
    }
}

impl Registry {
    /// The texts of a language, a category, and the integrations if the request names some.
    fn resources(&self, request: &Value) -> Map<String, Value> {
        let language = request["language"].as_str().unwrap_or("en");
        let category = request["category"].as_str();
        let integrations = texts(&request["integration"]);
        let wanted = |key: &str| {
            // component.<integration>.<category>.…
            let mut parts = key.split('.').skip(1);
            let integration = parts.next().unwrap_or("");
            parts.next() == category
                && (integrations.is_empty() || integrations.iter().any(|i| i == integration))
        };
        ["en", language]
            .into_iter()
            .filter_map(|language| self.translations.get(language))
            .flatten()
            .filter(|(key, _)| wanted(key))
            .map(|(key, text)| (key.clone(), text.as_str().into()))
            .collect()
    }
}
