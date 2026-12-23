// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The check of the members of a request. Home Assistant refuses a missing member, one of the wrong
//! type, and one it does not know.

use serde_json::Value;

/// The type of a member.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    Text,
    TextOrNull,
    Whole,
    Number,
    Flag,
    Object,
    /// A text or a list of texts.
    Texts,
}

impl Kind {
    fn fits(self, value: &Value) -> bool {
        match self {
            Self::Text => value.is_string(),
            Self::TextOrNull => value.is_string() || value.is_null(),
            Self::Whole => value.is_u64() || value.is_i64(),
            Self::Number => value.is_number(),
            Self::Flag => value.is_boolean(),
            Self::Object => value.is_object(),
            Self::Texts => match value {
                Value::Array(list) => list.iter().all(Value::is_string),
                value => value.is_string(),
            },
        }
    }
}

/// Checks the members of a message besides `id` and `type`. The error is the text of the answer
/// `invalid_format`.
pub(crate) fn check(
    message: &Value,
    required: &[(&str, Kind)],
    optional: &[(&str, Kind)],
) -> Result<(), String> {
    if let Some((name, _)) = required
        .iter()
        .find(|(name, _)| message.get(name).is_none())
    {
        return Err(format!("required key not provided @ data['{name}']"));
    }
    for (name, value) in message.as_object().into_iter().flatten() {
        if name == "id" || name == "type" {
            continue;
        }
        let known = required.iter().chain(optional).find(|(key, _)| key == name);
        match known {
            None => return Err(format!("extra keys not allowed @ data['{name}']")),
            Some((_, kind)) if !kind.fits(value) => {
                return Err(format!("expected {kind:?} for data['{name}']"));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// The texts of a member that is a text, a list of texts, or missing.
pub(crate) fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(list) => {
            let texts = list.iter().filter_map(Value::as_str);
            texts.map(str::to_owned).collect()
        }
        _ => Vec::new(),
    }
}
