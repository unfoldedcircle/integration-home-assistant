// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The messages: reading what Home Assistant sent, and writing what is sent to it.

use std::borrow::Cow;
use std::fmt;

use bytes::Bytes;
use serde_json::{Map, Value, json};
use tracing::warn;

use crate::RequestError;

/// The members of a message besides its `id` and `type`.
pub type Fields = Map<String, Value>;

/// The type of a message that calls a service.
const CALL_SERVICE: &str = "call_service";

/// The member that holds the access token.
const ACCESS_TOKEN: &str = "access_token";

/// What a text of Home Assistant says, before anybody looked whether its identifier is known.
#[derive(Debug, PartialEq)]
pub(super) enum Incoming {
    AuthRequired,
    AuthOk {
        ha_version: String,
    },
    AuthInvalid {
        message: String,
    },
    Pong,
    Result {
        id: u32,
        outcome: Result<Value, RequestError>,
    },
    Event {
        id: u32,
        event: Value,
    },
    /// A type that is not known, no type, or an answer without an identifier of ours.
    Unknown,
    /// No JSON object.
    Unreadable,
}

impl Incoming {
    /// Reads a text. A large content, such as a list of states, is moved out of the parsed text and
    /// not copied.
    pub(super) fn read(text: &str) -> Self {
        let mut message = match serde_json::from_str(text) {
            Ok(Value::Object(message)) => message,
            Ok(_) => {
                warn!("Home Assistant sent a text that is no JSON object");
                return Self::Unreadable;
            }
            Err(error) => {
                // The error names a position and no content.
                warn!("Home Assistant sent a text that is no JSON: {error}");
                return Self::Unreadable;
            }
        };
        let kind = text_of(&mut message, "type");
        match kind.as_str() {
            "auth_required" => Self::AuthRequired,
            "auth_ok" => Self::AuthOk {
                ha_version: text_of(&mut message, "ha_version"),
            },
            "auth_invalid" => Self::AuthInvalid {
                message: text_of(&mut message, "message"),
            },
            "pong" => Self::Pong,
            "result" => match id_of(&message) {
                Some(id) => Self::Result {
                    id,
                    outcome: outcome_of(message),
                },
                None => Self::Unknown,
            },
            "event" => match id_of(&message) {
                Some(id) => Self::Event {
                    id,
                    event: message.remove("event").unwrap_or_default(),
                },
                None => Self::Unknown,
            },
            _ => Self::Unknown,
        }
    }
}

/// A text member, or an empty text if there is none.
fn text_of(message: &mut Fields, name: &str) -> String {
    match message.remove(name) {
        Some(Value::String(text)) => text,
        _ => String::new(),
    }
}

fn id_of(message: &Fields) -> Option<u32> {
    let id = message.get("id")?.as_u64()?;
    u32::try_from(id).ok()
}

fn outcome_of(mut message: Fields) -> Result<Value, RequestError> {
    if message.get("success") == Some(&Value::Bool(true)) {
        return Ok(message.remove("result").unwrap_or_default());
    }
    let mut error = match message.remove("error") {
        Some(Value::Object(error)) => error,
        _ => Fields::new(),
    };
    Err(RequestError::Failed {
        code: text_of(&mut error, "code"),
        message: text_of(&mut error, "message"),
    })
}

/// The content of a message, as the transport takes it.
///
/// Its `Debug` output shows the size only: a text can hold the access token.
#[derive(Clone, PartialEq, Eq)]
pub enum Frame {
    /// A text message.
    Text(String),
    /// A binary message.
    Binary(Bytes),
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Binary(data) => write!(f, "Binary({} bytes)", data.len()),
        }
    }
}

/// A message to Home Assistant.
///
/// Its `Debug` output does not show the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    kind: String,
    frame: Frame,
    /// Whether the text holds the access token.
    secret: bool,
    /// Set if the message calls a service.
    call: Option<ServiceCall>,
}

impl Message {
    /// The answer to `auth_required`. It has no identifier.
    pub(super) fn auth(token: &str) -> Self {
        Self {
            kind: "auth".to_owned(),
            frame: Frame::Text(json!({"type": "auth", ACCESS_TOKEN: token}).to_string()),
            secret: true,
            call: None,
        }
    }

    /// A message with an identifier. An `id` or `type` in the fields is replaced.
    pub(super) fn numbered(id: u32, kind: &str, mut fields: Fields) -> Self {
        let secret = fields.contains_key(ACCESS_TOKEN);
        let call = (kind == CALL_SERVICE).then(|| ServiceCall::of(&fields));
        fields.insert("id".to_owned(), id.into());
        fields.insert("type".to_owned(), kind.into());
        Self {
            kind: kind.to_owned(),
            frame: Frame::Text(Value::Object(fields).to_string()),
            secret,
            call,
        }
    }

    /// Audio of a voice session: the byte `handler`, followed by the data. Without data it is the
    /// end of the audio.
    #[must_use]
    pub fn audio(handler: u8, data: &[u8]) -> Self {
        let mut content = Vec::with_capacity(data.len() + 1);
        content.push(handler);
        content.extend_from_slice(data);
        Self {
            kind: "audio".to_owned(),
            frame: Frame::Binary(content.into()),
            secret: false,
            call: None,
        }
    }

    /// The type of the message, and `audio` for a binary one.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// What a log may show of the message: its text, but only the type if it holds the access
    /// token, and only the size if it is binary.
    #[must_use]
    pub fn for_log(&self) -> Cow<'_, str> {
        match &self.frame {
            Frame::Text(_) if self.secret => Cow::Borrowed(&self.kind),
            Frame::Text(text) => Cow::Borrowed(text),
            Frame::Binary(data) => Cow::Owned(format!("binary, {} bytes", data.len())),
        }
    }

    /// The content, to be handed to the transport.
    #[must_use]
    pub fn into_frame(self) -> Frame {
        self.frame
    }

    /// The service the message calls, if it is a `call_service`.
    pub(super) fn service_call(&self) -> Option<&ServiceCall> {
        self.call.as_ref()
    }
}

/// What the log shows of a service call that is dropped. The data of the call is not part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ServiceCall {
    service: String,
    entity: String,
}

impl ServiceCall {
    fn of(fields: &Fields) -> Self {
        let text = |value: Option<&Value>| match value {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => "?".to_owned(),
        };
        let domain = text(fields.get("domain"));
        let service = text(fields.get("service"));
        let target = fields.get("target");
        Self {
            service: format!("{domain}.{service}"),
            entity: text(target.and_then(|target| target.get("entity_id"))),
        }
    }
}

impl fmt::Display for ServiceCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} for {}", self.service, self.entity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(value: Value) -> Fields {
        match value {
            Value::Object(fields) => fields,
            other => panic!("no object: {other}"),
        }
    }

    fn json_of(message: Message) -> Value {
        match message.into_frame() {
            Frame::Text(text) => serde_json::from_str(&text).expect("JSON"),
            Frame::Binary(_) => panic!("a binary message"),
        }
    }

    fn failed(code: &str, message: &str) -> Result<Value, RequestError> {
        Err(RequestError::Failed {
            code: code.to_owned(),
            message: message.to_owned(),
        })
    }

    #[test]
    fn the_messages_of_the_authentication_are_read() {
        let hello = r#"{"type": "auth_required", "ha_version": "2026.12.3"}"#;
        assert_eq!(Incoming::read(hello), Incoming::AuthRequired);
        assert_eq!(
            Incoming::read(r#"{"type": "auth_ok", "ha_version": "2026.12.3"}"#),
            Incoming::AuthOk {
                ha_version: "2026.12.3".to_owned()
            }
        );
        assert_eq!(
            Incoming::read(r#"{"type": "auth_invalid", "message": "Invalid access token"}"#),
            Incoming::AuthInvalid {
                message: "Invalid access token".to_owned()
            }
        );
    }

    #[test]
    fn a_missing_version_or_message_is_an_empty_text() {
        assert_eq!(
            Incoming::read(r#"{"type": "auth_ok"}"#),
            Incoming::AuthOk {
                ha_version: String::new()
            }
        );
        assert_eq!(
            Incoming::read(r#"{"type": "auth_invalid", "message": 5}"#),
            Incoming::AuthInvalid {
                message: String::new()
            }
        );
    }

    #[test]
    fn a_text_that_is_no_json_object_is_unreadable() {
        for text in ["no json", "", "[]", "5", "null", "\"text\"", "{\"id\": 1"] {
            assert_eq!(Incoming::read(text), Incoming::Unreadable, "{text}");
        }
    }

    #[test]
    fn json_nested_without_an_end_is_unreadable() {
        let text = "{\"a\":".repeat(100_000);
        assert_eq!(Incoming::read(&text), Incoming::Unreadable);
    }

    #[test]
    fn a_message_of_an_unknown_type_or_without_one_is_unknown() {
        for text in ["{}", r#"{"type": "news"}"#, r#"{"type": 5, "id": 1}"#] {
            assert_eq!(Incoming::read(text), Incoming::Unknown, "{text}");
        }
    }

    #[test]
    fn an_answer_without_an_identifier_of_ours_is_unknown() {
        for id in ["-1", "1.5", "4294967296", "4294967297", "\"1\"", "null"] {
            for kind in ["result", "event"] {
                let text = format!(r#"{{"id": {id}, "type": "{kind}", "success": true}}"#);
                assert_eq!(Incoming::read(&text), Incoming::Unknown, "{text}");
            }
        }
        let text = r#"{"type": "result", "success": true}"#;
        assert_eq!(Incoming::read(text), Incoming::Unknown);
    }

    #[test]
    fn a_successful_result_has_its_content() {
        let outcome = |text: &str| match Incoming::read(text) {
            Incoming::Result { id: 3, outcome } => outcome,
            other => panic!("{other:?}"),
        };
        let text = r#"{"id": 3, "type": "result", "success": true, "result": {"a": 1}}"#;
        assert_eq!(outcome(text), Ok(json!({"a": 1})));
        let text = r#"{"id": 3, "type": "result", "success": true}"#;
        assert_eq!(outcome(text), Ok(Value::Null));
    }

    #[test]
    fn a_result_without_success_true_has_failed() {
        let error = r#""error": {"code": "not_found", "message": "Gone"}"#;
        for (rest, expected) in [
            (
                format!(r#""success": false, {error}"#),
                failed("not_found", "Gone"),
            ),
            (error.to_owned(), failed("not_found", "Gone")),
            (r#""result": 1"#.to_owned(), failed("", "")),
            (r#""success": "true""#.to_owned(), failed("", "")),
            (
                r#""success": false, "error": {"code": 3}"#.to_owned(),
                failed("", ""),
            ),
            (
                r#""success": false, "error": "text""#.to_owned(),
                failed("", ""),
            ),
        ] {
            let text = format!(r#"{{"id": 3, "type": "result", {rest}}}"#);
            assert_eq!(
                Incoming::read(&text),
                Incoming::Result {
                    id: 3,
                    outcome: expected
                },
                "{text}"
            );
        }
    }

    #[test]
    fn a_list_of_states_of_five_megabytes_is_read() {
        let state = json!({
            "entity_id": "sensor.power",
            "state": "12.5",
            "attributes": {"friendly_name": "x".repeat(400), "unit_of_measurement": "W"},
        })
        .to_string();
        let count = 5 * 1024 * 1024 / state.len() + 1;
        let states = vec![state.as_str(); count].join(",");
        let text =
            format!(r#"{{"id": 7, "type": "result", "success": true, "result": [{states}]}}"#);
        assert!(text.len() > 5 * 1024 * 1024);

        let Incoming::Result {
            id: 7,
            outcome: Ok(Value::Array(states)),
        } = Incoming::read(&text)
        else {
            panic!("no list of states");
        };
        assert_eq!(states.len(), count);
        assert_eq!(states[count - 1]["entity_id"], "sensor.power");
    }

    #[test]
    fn auth_has_the_token_and_no_identifier() {
        assert_eq!(
            json_of(Message::auth("secret-token")),
            json!({"type": "auth", "access_token": "secret-token"})
        );
    }

    #[test]
    fn neither_debug_nor_the_log_shows_a_token() {
        let with_token = fields(json!({"access_token": "secret-token"}));
        for (message, kind) in [
            (Message::auth("secret-token"), "auth"),
            (Message::numbered(1, "something", with_token), "something"),
        ] {
            assert!(!format!("{message:?}").contains("secret-token"));
            assert_eq!(message.for_log(), kind);
            let frame = message.into_frame();
            assert!(!format!("{frame:?}").contains("secret-token"));
        }
    }

    #[test]
    fn the_log_shows_a_text_and_of_audio_the_size() {
        let ping = Message::numbered(1, "ping", Fields::new());
        assert_eq!(ping.for_log(), r#"{"id":1,"type":"ping"}"#);
        assert_eq!(Message::audio(1, &[2, 3]).for_log(), "binary, 3 bytes");
    }

    #[test]
    fn fields_cannot_change_the_identifier_or_the_type() {
        let fields = fields(json!({"id": 99, "type": "other", "language": "de"}));
        assert_eq!(
            json_of(Message::numbered(4, "frontend/get_translations", fields)),
            json!({"id": 4, "type": "frontend/get_translations", "language": "de"})
        );
    }

    #[test]
    fn audio_starts_with_the_byte_of_its_handler() {
        let frame = Message::audio(1, &[7, 8]).into_frame();
        assert_eq!(frame, Frame::Binary(Bytes::from_static(&[1, 7, 8])));
        let end = Message::audio(1, &[]).into_frame();
        assert_eq!(end, Frame::Binary(Bytes::from_static(&[1])));
    }

    #[test]
    fn a_service_call_without_a_target_still_has_a_name() {
        let call = ServiceCall::of(&fields(json!({"domain": "scene", "service": "reload"})));
        assert_eq!(call.to_string(), "scene.reload for ?");
    }
}
