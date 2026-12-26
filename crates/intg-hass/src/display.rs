// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! How Home Assistant displays its sensors: with how many decimal places, and which text a state has.
//!
//! The state of a sensor is often a technical key, such as `returning_home`. Home Assistant shows a
//! translated text for it. A Remote cannot look it up: it does not know the integration.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use ha_client::{Fields, HaClient, RequestError};
use serde_json::{Value, json};
use tokio::time::Instant;
use tracing::{debug, warn};

use crate::entities::Registered;

/// How long reading all of it may take. A request of a Remote is answered after 5 seconds in any
/// case, and the states are read after this.
const LIMIT: Duration = Duration::from_secs(3);

/// The translation of an entity in its integration.
#[derive(Debug, PartialEq, Eq)]
struct TranslationKey {
    integration: String,
    key: String,
}

/// What Home Assistant says about displaying its sensors, in one language.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Display {
    /// The decimal places of the sensors that have a precision.
    precisions: HashMap<String, u32>,
    keys: HashMap<String, TranslationKey>,
    /// The texts of sensor states by their keys in Home Assistant.
    texts: HashMap<String, String>,
    /// The media players in the registry, with their integrations.
    players: HashMap<String, Registered>,
}

impl Display {
    /// Reads it from Home Assistant. `None` if that is not possible: before version 2023.3 there is
    /// no such list. Without the translations it has no texts.
    pub(crate) async fn read(client: HaClient, language: String) -> Option<Self> {
        let end = Instant::now() + LIMIT;
        let list = client.request(
            "config/entity_registry/list_for_display",
            Fields::new(),
            LIMIT,
        );
        let mut read = match list.await {
            Ok(list) => Self::parse(&list),
            Err(error) => {
                failed("the display list", &error);
                return None;
            }
        };
        let integrations: BTreeSet<&str> = read
            .keys
            .values()
            .map(|key| key.integration.as_str())
            .collect();
        let texts = async |category: &str, integrations: Value| {
            let fields = [
                ("language", language.as_str().into()),
                ("category", category.into()),
                ("integration", integrations),
            ];
            let fields = fields.map(|(name, value): (_, Value)| (name.to_owned(), value));
            let limit = end.saturating_duration_since(Instant::now());
            let answer = client.request(
                "frontend/get_translations",
                Fields::from_iter(fields),
                limit,
            );
            match answer.await {
                Ok(answer) => sensor_states(&answer),
                Err(error) => {
                    failed("the translations", &error);
                    HashMap::new()
                }
            }
        };
        let entities = async {
            if integrations.is_empty() {
                HashMap::new()
            } else {
                texts("entity", json!(integrations)).await
            }
        };
        let (entities, classes) =
            tokio::join!(entities, texts("entity_component", json!(["sensor"])));
        read.texts = entities;
        read.texts.extend(classes);
        debug!(
            precisions = read.precisions.len(),
            texts = read.texts.len(),
            language,
            "the display information of Home Assistant is read"
        );
        Some(read)
    }

    /// Reads the display list. Its members have short names: `ei` is the entity, `dp` the
    /// precision, `pl` the integration, `tk` the key of the translation, and `hb` is there if the
    /// entity is hidden.
    pub(crate) fn parse(list: &Value) -> Self {
        let mut display = Self::default();
        let entities = list["entities"].as_array().into_iter().flatten();
        for entity in entities {
            let Some(id) = entity["ei"].as_str() else {
                continue;
            };
            if id.starts_with("media_player.")
                && let Some(integration) = entity["pl"].as_str()
            {
                let player = Registered {
                    integration: integration.to_owned(),
                    hidden: entity["hb"].as_bool().unwrap_or_default(),
                };
                display.players.insert(id.to_owned(), player);
            }
            if !is_sensor(id) {
                continue;
            }
            let precision = entity["dp"].as_u64();
            if let Some(precision) = precision.and_then(|value| u32::try_from(value).ok()) {
                display.precisions.insert(id.to_owned(), precision);
            }
            if let (Some(integration), Some(key)) = (entity["pl"].as_str(), entity["tk"].as_str()) {
                let key = TranslationKey {
                    integration: integration.to_owned(),
                    key: key.to_owned(),
                };
                display.keys.insert(id.to_owned(), key);
            }
        }
        display
    }

    /// The media players in the registry.
    pub(crate) fn players(&self) -> &HashMap<String, Registered> {
        &self.players
    }

    /// How many decimal places Home Assistant shows of this sensor.
    pub(crate) fn precision(&self, entity_id: &str) -> Option<u32> {
        self.precisions.get(entity_id).copied()
    }

    /// The text for a state of this sensor. Home Assistant looks it up in the same order: for the
    /// entity in its integration, for the device class, for any sensor.
    pub(crate) fn text(&self, entity_id: &str, class: Option<&str>, state: &str) -> Option<&str> {
        if self.texts.is_empty() {
            return None;
        }
        let entity = self
            .keys
            .get(entity_id)
            .map(|TranslationKey { integration, key }| {
                format!("component.{integration}.entity.sensor.{key}.state.{state}")
            });
        let of_class = |class| format!("component.sensor.entity_component.{class}.state.{state}");
        let keys = [entity, class.map(of_class), Some(of_class("_"))];
        let mut keys = keys.iter().flatten();
        keys.find_map(|key| self.texts.get(key)).map(String::as_str)
    }
}

/// Without it the driver goes on. The end of the connection is reported elsewhere.
fn failed(what: &str, error: &RequestError) {
    if *error != RequestError::ConnectionEnded {
        warn!(%error, "Home Assistant has not sent {what}");
    }
}

fn is_sensor(entity_id: &str) -> bool {
    entity_id.starts_with("sensor.")
}

/// The texts of sensor states. An answer has all texts of a category: names, attributes, and those of
/// other entities.
fn sensor_states(answer: &Value) -> HashMap<String, String> {
    let is_state = |key: &str| {
        matches!(
            key.split('.').collect::<Vec<_>>()[..],
            ["component", _, "entity", "sensor", _, "state", _]
                | ["component", "sensor", "entity_component", _, "state", _]
        )
    };
    let resources = answer["resources"].as_object().into_iter().flatten();
    resources
        .filter(|(key, _)| is_state(key))
        .filter_map(|(key, text)| Some((key.clone(), text.as_str()?.to_owned())))
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// The language of Home Assistant for a language code of a Remote, such as `de_CH`. Home Assistant
/// has regional variants of a few languages only, and gives English texts for one it does not know.
pub(crate) fn language(code: &str) -> String {
    let (language, country) = code.split_once(['_', '-']).unwrap_or((code, ""));
    let (language, country) = (language.to_lowercase(), country.to_uppercase());
    let language = match (language.as_str(), country.as_str()) {
        ("", _) => "en",
        ("en", "GB") => "en-GB",
        ("pt", "BR") => "pt-BR",
        ("es", "419") => "es-419",
        ("zh", "TW" | "HK" | "MO") => "zh-Hant",
        ("zh", _) => "zh-Hans",
        // Bokmål
        ("no", _) => "nb",
        (language, _) => language,
    };
    language.to_owned()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A display list with one sensor that has a precision and one with a translation.
    pub(crate) fn display() -> Display {
        let list = json!({"entities": [
            {"ei": "sensor.energy", "pl": "meter", "dp": 2},
            {"ei": "sensor.vacuum_error", "pl": "roborock", "tk": "vacuum_error"},
            {"ei": "binary_sensor.door", "pl": "zha", "tk": "door", "dp": 1},
            {"ei": "sensor.large", "dp": u64::MAX},
            {"pl": "without_an_entity", "dp": 1},
        ]});
        let texts = json!({"resources": {
            "component.roborock.entity.sensor.vacuum_error.state.lidar_blocked": "LiDAR blockiert",
            "component.roborock.entity.sensor.vacuum_error.name": "Staubsauger-Fehler",
            "component.roborock.entity.sensor.status.state_attributes.mode.state.auto": "Auto",
            "component.roborock.entity.select.mop_mode.state.deep": "Tief",
            "component.roborock.entity.sensor.vacuum_error.state.empty": "",
            "component.roborock.entity.sensor.vacuum_error.state.number": 1,
            "component.sensor.entity_component.enum.state.idle": "Leerlauf (Klasse)",
            "component.sensor.entity_component._.state.idle": "Leerlauf",
            "component.sensor.entity_component._.state.2026-11-15": "never used",
            "component.sensor.entity_component.battery.name": "Batterie",
            "component.binary_sensor.entity_component.door.state.on": "Offen",
        }});
        let texts = sensor_states(&texts);
        assert_eq!(texts.len(), 4);
        Display {
            texts,
            ..Display::parse(&list)
        }
    }

    #[test]
    fn the_media_players_have_their_integration() {
        let list = json!({"entities": [
            {"ei": "media_player.kitchen", "pl": "sonos"},
            {"ei": "media_player.guest", "pl": "heos", "hb": true},
            {"ei": "media_player.odd"},
            {"ei": "light.kitchen", "pl": "hue"},
        ]});
        let player = |integration: &str, hidden| Registered {
            integration: integration.to_owned(),
            hidden,
        };
        let expected = HashMap::from([
            ("media_player.kitchen".to_owned(), player("sonos", false)),
            ("media_player.guest".to_owned(), player("heos", true)),
        ]);
        assert_eq!(*Display::parse(&list).players(), expected);
    }

    #[test]
    fn only_sensors_are_read_from_the_list() {
        let display = display();
        assert_eq!(
            display.precisions,
            HashMap::from([("sensor.energy".into(), 2)])
        );
        assert_eq!(
            display.keys.keys().collect::<Vec<_>>(),
            ["sensor.vacuum_error"]
        );
        for nothing in [json!(null), json!({}), json!({"entities": 5})] {
            assert_eq!(Display::parse(&nothing), Display::default());
            assert!(sensor_states(&nothing).is_empty());
        }
    }

    #[test]
    fn a_text_is_looked_up_as_in_home_assistant() {
        let display = display();
        let (vacuum, printer) = ("sensor.vacuum_error", "sensor.printer");
        for (id, class, state, expected) in [
            (
                vacuum,
                Some("enum"),
                "lidar_blocked",
                Some("LiDAR blockiert"),
            ),
            (vacuum, Some("enum"), "idle", Some("Leerlauf (Klasse)")),
            (vacuum, None, "idle", Some("Leerlauf")),
            (vacuum, None, "empty", None),
            (vacuum, Some("enum"), "new_error", None),
            (printer, Some("enum"), "idle", Some("Leerlauf (Klasse)")),
            (printer, Some("other"), "idle", Some("Leerlauf")),
            (printer, None, "lidar_blocked", None),
        ] {
            assert_eq!(
                display.text(id, class, state),
                expected,
                "{id} {class:?} {state}"
            );
        }
        assert_eq!(Display::default().text(printer, None, "idle"), None);
    }

    #[test]
    fn a_language_code_becomes_a_language_of_home_assistant() {
        for (code, expected) in [
            ("de_CH", "de"),
            ("de", "de"),
            ("en_US", "en"),
            ("en_GB", "en-GB"),
            ("en-gb", "en-GB"),
            ("pt_PT", "pt"),
            ("pt_BR", "pt-BR"),
            ("es_419", "es-419"),
            ("es_ES", "es"),
            ("no_NO", "nb"),
            ("zh_CN", "zh-Hans"),
            ("zh", "zh-Hans"),
            ("zh_TW", "zh-Hant"),
            ("zh_HK", "zh-Hant"),
            ("zh_MO", "zh-Hant"),
            ("FR_fr", "fr"),
            ("", "en"),
        ] {
            assert_eq!(language(code), expected, "{code}");
        }
    }
}
