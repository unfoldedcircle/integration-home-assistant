// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The texts of the driver, in every language of `locales/`.

use ucr_integration::Text;
use ucr_integration::i18n::{Args, Catalog, CatalogError};

/// The language and the content of each document, written by the build script.
const DOCUMENTS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// All texts by their key. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Texts(Catalog);

/// The texts of a part of the driver, by their key in it. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Section {
    texts: Texts,
    name: &'static str,
}

impl Texts {
    /// Reads the documents.
    ///
    /// # Errors
    ///
    /// [`CatalogError`] if one of them is not valid, which the tests do not let through
    pub(crate) fn new() -> Result<Self, CatalogError> {
        let builder = Catalog::builder();
        let documents = DOCUMENTS.iter();
        let builder = documents.fold(builder, |all, (language, json)| {
            all.language(*language, *json)
        });
        Ok(Self(builder.build()?))
    }

    /// The texts of the setup.
    pub(crate) fn setup(&self) -> Section {
        let texts = self.clone();
        Section {
            texts,
            name: "setup",
        }
    }

    /// The name of the voice assistant. The driver before had it by language only, such as `de`: a
    /// Remote finds it there as well, also in a variant the driver has no text for.
    pub(crate) fn assistant(&self) -> Text {
        let name = self.0.text("assist.name");
        let languages = self.0.languages().into_iter();
        languages.fold(name.clone(), |all, variant| {
            let language = variant.split('_').next().unwrap_or(variant);
            match name.get(variant) {
                Some(text) if language != "en" => all.with(language, text),
                _ => all,
            }
        })
    }
}

impl Section {
    pub(crate) fn get(&self, key: &str) -> Text {
        self.texts.0.text(&format!("{}.{key}", self.name))
    }

    pub(crate) fn with(&self, key: &str, args: &Args) -> Text {
        self.texts.0.format(&format!("{}.{key}", self.name), args)
    }

    /// What is wrong with the field that has this label.
    pub(crate) fn about(&self, label: &str, message: &Text) -> Text {
        let label = self.get(label);
        let in_language = |language: &str| {
            let (label, message) = (label.get(language), message.get(language));
            Some(format!("{}: {}", label?, message?))
        };
        let english = Text::en(in_language("en").unwrap_or_default());
        let languages = self.texts.0.languages();
        languages
            .into_iter()
            .fold(english, |text, language| match in_language(language) {
                Some(translated) => text.with(language, translated),
                None => text,
            })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use serde_json::Value;

    use super::*;

    const LANGUAGES: [&str; 15] = [
        "da_DK", "de_CH", "de_DE", "en_US", "es_ES", "fi_FI", "fr_FR", "hu_HU", "it_IT", "nl_NL",
        "no_NO", "pl_PL", "pt_PT", "sk_SK", "sv_SE",
    ];

    /// The texts of a document by their whole key.
    fn flat(prefix: &str, value: &Value, texts: &mut BTreeMap<String, String>) {
        match value {
            Value::Object(members) => {
                for (name, value) in members {
                    flat(&format!("{prefix}.{name}"), value, texts);
                }
            }
            text => {
                let text = text.as_str().expect("a text");
                texts.insert(prefix.to_owned(), text.to_owned());
            }
        }
    }

    fn parameters(text: &str) -> BTreeSet<&str> {
        let parts = text.split('{').skip(1);
        parts.filter_map(|part| part.split('}').next()).collect()
    }

    #[test]
    fn every_language_has_every_text_with_the_same_parameters() {
        let languages: Vec<_> = DOCUMENTS.iter().map(|(language, _)| *language).collect();
        assert_eq!(languages, LANGUAGES);
        let read = |json: &str| {
            let mut texts = BTreeMap::new();
            let json = serde_json::from_str(json).expect("JSON");
            flat("", &json, &mut texts);
            texts
        };
        let english = DOCUMENTS.iter().find(|(language, _)| *language == "en_US");
        let english = read(english.expect("English").1);
        for (language, json) in DOCUMENTS {
            let texts = read(json);
            assert!(texts.keys().eq(english.keys()), "{language}");
            for (key, text) in &texts {
                assert!(!text.trim().is_empty(), "{language} {key}");
                assert_eq!(
                    parameters(text),
                    parameters(&english[key]),
                    "{language} {key}"
                );
            }
        }
        Texts::new().expect("valid documents");
    }

    /// The languages of a Remote, without the country.
    #[test]
    fn the_introduction_page_has_the_same_languages() {
        let metadata: Value = serde_json::from_str(crate::DRIVER_JSON).expect("JSON");
        let page = &metadata["setup_data_schema"];
        let settings = page["settings"].as_array().expect("a list");
        let info = &settings[0];
        let texts = [
            &metadata["description"],
            &page["title"],
            &info["label"],
            &info["field"]["label"]["value"],
            &settings[1]["label"],
        ];
        for text in texts {
            for language in LANGUAGES {
                let language = &language[..2];
                assert!(text[language].is_string(), "{language} {text}");
            }
        }
    }

    #[test]
    fn a_message_about_a_field_has_its_label_in_each_language() {
        let texts = Texts::new().expect("valid documents").setup();
        let message = texts.get("error.token_missing");
        let text = texts.about("url.label", &message);
        assert_eq!(
            text.get("en"),
            Some("WebSocket API URL: Enter an access token.")
        );
        assert_eq!(
            text.get("de_CH"),
            Some("WebSocket API URL: Gib ein Zugriffstoken ein.")
        );
    }

    #[test]
    fn the_voice_assistant_keeps_the_languages_it_had() {
        let name = Texts::new().expect("valid documents").assistant();
        for (language, expected) in [
            ("en", "Voice assistant (Assist)"),
            ("de", "Sprachassistent (Assist)"),
            ("es", "Asistente de voz (Assist)"),
            ("fr", "Assistant vocal (Assist)"),
            ("it", "Assistenti vocali (Assist)"),
            ("nl", "Spraakassistent (Assist)"),
            ("no", "Språkassistent (Assist)"),
            ("pt", "Assistente de voz (Assist)"),
            ("sv", "Språkassistent (Assist)"),
        ] {
            assert_eq!(name.get(language), Some(expected), "{language}");
        }
        assert_eq!(name.get("de_CH"), name.get("de"));
        assert!(name.get("pl_PL").is_some());
    }
}
