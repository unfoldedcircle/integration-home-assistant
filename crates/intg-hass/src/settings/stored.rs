// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The form of the stored file `home-assistant.json`.
//!
//! It is a contract in both directions: the files of every version since 0.2.0 are read, and the
//! released driver 0.20 reads what is written here. So a member keeps its name, its type and its
//! unit, and is also written when it has no effect any more.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ConnectionSettings, DEFAULT_URL};

/// The whole file. What else it holds is ignored.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredFile {
    pub hass: Hass,
}

/// The settings of a setup. What the file does not hold has its default.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Hass {
    /// Not checked yet: an address from the environment takes its place, also of an invalid one.
    pub url: String,
    pub token: String,
    #[serde(flatten)]
    pub connection: ConnectionSettings,
}

impl Default for Hass {
    fn default() -> Self {
        Self {
            url: DEFAULT_URL.to_owned(),
            token: String::new(),
            connection: ConnectionSettings::default(),
        }
    }
}

/// Reads the content of the file.
///
/// It may have been written by hand: a byte order mark at its start is skipped, and of a member
/// that is there twice the last one counts, as in the released driver.
///
/// # Errors
///
/// Why it cannot be used, without any of its content: that can be the access token.
pub fn parse(content: &[u8]) -> Result<Hass, String> {
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    let content: Value = serde_json::from_slice(content).map_err(|error| error.to_string())?;
    let file: StoredFile = serde_json::from_value(content)
        .map_err(|_| "a setting has a value of the wrong type or out of range".to_owned())?;
    Ok(file.hass)
}

/// Reads numbers and switches in each form in which the released driver reads them: a file that
/// was written by hand may have them as text.
pub(super) mod lenient {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    /// A whole number that fits into the type.
    pub fn integer<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: TryFrom<u64>,
    {
        let number = match Value::deserialize(deserializer)? {
            Value::Number(number) => number
                .as_u64()
                // With a fraction. A negative number is none, neither with nor without one.
                .or_else(|| number.as_f64().filter(|_| !number.is_i64()).and_then(round)),
            Value::Bool(on) => Some(on.into()),
            Value::String(text) => switch(&text).map(u64::from).or_else(|| text.parse().ok()),
            _ => None,
        };
        let number = number.and_then(|number| T::try_from(number).ok());
        // Without the value: it could be a token in the wrong place.
        number.ok_or_else(|| D::Error::custom("no whole number, or out of range"))
    }

    fn round(number: f64) -> Option<u64> {
        // The conversion cannot lose anything but the fraction in this range.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (0.0..=f64::from(u32::MAX))
            .contains(&number)
            .then(|| number.round() as u64)
    }

    /// A number with a fraction.
    pub fn float<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
        let number = match Value::deserialize(deserializer)? {
            Value::Number(number) => number.as_f64(),
            Value::Bool(on) => Some(f64::from(u8::from(on))),
            Value::String(text) => switch(&text)
                .map(|on| f64::from(u8::from(on)))
                .or_else(|| text.parse().ok()),
            _ => None,
        };
        #[allow(clippy::cast_possible_truncation)]
        let number = number.map(|number| number as f32);
        number.ok_or_else(|| D::Error::custom("no number"))
    }

    /// A switch.
    pub fn boolean<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
        let on = match Value::deserialize(deserializer)? {
            Value::Bool(on) => Some(on),
            Value::Number(number) => number.as_f64().map(|number| number != 0.0),
            Value::String(text) => match text.as_str() {
                "1" => Some(true),
                "0" => Some(false),
                text => switch(text),
            },
            _ => None,
        };
        on.ok_or_else(|| D::Error::custom("no switch"))
    }

    fn switch(text: &str) -> Option<bool> {
        match text.to_lowercase().as_str() {
            "true" | "on" | "yes" => Some(true),
            "false" | "off" | "no" => Some(false),
            _ => None,
        }
    }
}
