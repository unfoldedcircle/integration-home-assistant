// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What an event of an Assist pipeline means for a voice command.

use serde_json::Value;
use ucr_integration::voice::VoiceError;

/// The meaning of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Meaning {
    /// Home Assistant listens. The audio goes to the handler with this number.
    Listening(u8),
    /// The user has stopped speaking.
    Heard,
    /// The user has stopped speaking and has said this.
    Transcript(String),
    /// The command is carried out, or is not. An answer in another form than text has no text.
    Answer(Option<(bool, String)>),
    /// The address of the spoken answer and its type.
    Speech {
        url: String,
        mime_type: String,
    },
    Failed(VoiceError),
    /// The run is over.
    Ended,
    /// Nothing for the Remote.
    Nothing,
}

/// Reads an event. `server` is the address of Home Assistant for a Remote.
pub(super) fn meaning(event: &Value, server: &str) -> Meaning {
    let data = &event["data"];
    match event["type"].as_str().unwrap_or_default() {
        "run-start" => {
            let handler = data["runner_data"]["stt_binary_handler_id"].as_u64();
            match handler.and_then(|handler| u8::try_from(handler).ok()) {
                Some(handler) => Meaning::Listening(handler),
                None => Meaning::Failed(VoiceError::unexpected("Home Assistant takes no audio")),
            }
        }
        "stt-vad-end" => Meaning::Heard,
        "stt-end" => match data["stt_output"]["text"].as_str() {
            Some(text) => Meaning::Transcript(text.to_owned()),
            None => Meaning::Heard,
        },
        "intent-end" => Meaning::Answer(answer(&data["intent_output"]["response"])),
        "tts-end" => speech(&data["tts_output"], server).unwrap_or(Meaning::Nothing),
        "error" => {
            let text = |key: &str| data[key].as_str().unwrap_or_default();
            Meaning::Failed(failure(text("code"), text("message")))
        }
        "run-end" => Meaning::Ended,
        _ => Meaning::Nothing,
    }
}

fn answer(response: &Value) -> Option<(bool, String)> {
    let success = match response["response_type"].as_str()? {
        "action_done" | "query_answer" => true,
        "error" | "unknown" => false,
        _ => return None,
    };
    let text = response["speech"]["plain"]["speech"].as_str()?;
    Some((success, text.to_owned()))
}

fn speech(output: &Value, server: &str) -> Option<Meaning> {
    let url = output["url"].as_str()?;
    let mime_type = output["mime_type"].as_str()?.to_owned();
    let url = if url.starts_with('/') {
        format!("{server}{url}")
    } else {
        url.to_owned()
    };
    Some(Meaning::Speech { url, mime_type })
}

fn failure(code: &str, message: &str) -> VoiceError {
    match code {
        "timeout" => VoiceError::timeout(message),
        "stt-no-text-recognized" => VoiceError::no_text_recognized(message),
        "stt-provider-unsupported-metadata" => VoiceError::invalid_audio(message),
        "intent-failed" => VoiceError::intent_failed(message),
        "tts-failed" => VoiceError::tts_failed(message),
        "wake-engine-missing"
        | "wake-provider-missing"
        | "wake-stream-failed"
        | "wake-word-timeout"
        | "stt-provider-missing"
        | "intent-not-supported"
        | "tts-not-supported" => VoiceError::service_unavailable(message),
        _ => VoiceError::unexpected(message),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use ucr_integration::voice::VoiceErrorKind;

    use super::*;

    const SERVER: &str = "https://ha.example.com:443";

    fn read(kind: &str, data: &Value) -> Meaning {
        meaning(&json!({"type": kind, "data": data}), SERVER)
    }

    #[test]
    fn the_start_names_the_handler_of_the_audio() {
        let start = |id: Value| {
            read(
                "run-start",
                &json!({"runner_data": {"stt_binary_handler_id": id}}),
            )
        };
        assert_eq!(start(json!(1)), Meaning::Listening(1));
        assert!(matches!(start(json!(null)), Meaning::Failed(_)));
    }

    #[test]
    fn the_recognised_text_is_a_transcript() {
        let heard = read("stt-end", &json!({"stt_output": {"text": "turn on"}}));
        assert_eq!(heard, Meaning::Transcript("turn on".into()));
        assert_eq!(
            read("stt-end", &json!({"stt_output": null})),
            Meaning::Heard
        );
    }

    #[test]
    fn an_answer_has_a_text_and_whether_it_succeeded() {
        let answer = |kind: &str, speech: Value| {
            let response = json!({"response_type": kind, "speech": speech});
            read(
                "intent-end",
                &json!({"intent_output": {"response": response}}),
            )
        };
        let plain = || json!({"plain": {"speech": "Done", "extra_data": null}});
        for (kind, success) in [
            ("action_done", true),
            ("query_answer", true),
            ("error", false),
            ("unknown", false),
        ] {
            let expected = Meaning::Answer(Some((success, "Done".into())));
            assert_eq!(answer(kind, plain()), expected);
        }
        let none = Meaning::Answer(None);
        assert_eq!(answer("something_new", plain()), none);
        assert_eq!(
            answer("action_done", json!({"ssml": {"speech": "x"}})),
            none
        );
        assert_eq!(answer("action_done", json!({})), none);
        assert_eq!(read("intent-end", &json!({"intent_output": null})), none);
    }

    #[test]
    fn the_address_of_a_spoken_answer_is_whole() {
        let speech = |url: &str| {
            let output = json!({"url": url, "mime_type": "audio/mpeg"});
            match read("tts-end", &json!({"tts_output": output})) {
                Meaning::Speech { url, mime_type } => {
                    assert_eq!(mime_type, "audio/mpeg");
                    url
                }
                other => panic!("no speech: {other:?}"),
            }
        };
        assert_eq!(speech("/api/tts/a.mp3"), format!("{SERVER}/api/tts/a.mp3"));
        assert_eq!(speech("http://other/a.mp3"), "http://other/a.mp3");
        for output in [json!(null), json!({"url": "/a.mp3"})] {
            let event = read("tts-end", &json!({"tts_output": output}));
            assert_eq!(event, Meaning::Nothing);
        }
    }

    #[test]
    fn an_error_has_a_code_of_the_integration_api() {
        use VoiceErrorKind as Kind;
        for (code, expected) in [
            ("timeout", Kind::Timeout),
            ("stt-no-text-recognized", Kind::NoTextRecognized),
            ("stt-provider-unsupported-metadata", Kind::InvalidAudio),
            ("intent-failed", Kind::IntentFailed),
            ("tts-failed", Kind::TtsFailed),
            ("stt-provider-missing", Kind::ServiceUnavailable),
            ("intent-not-supported", Kind::ServiceUnavailable),
            ("tts-not-supported", Kind::ServiceUnavailable),
            ("wake-word-timeout", Kind::ServiceUnavailable),
            ("stt-stream-failed", Kind::Unexpected),
            ("intent-busy", Kind::Unexpected),
            ("", Kind::Unexpected),
        ] {
            let event = read("error", &json!({"code": code, "message": "why"}));
            let Meaning::Failed(error) = event else {
                panic!("no error: {event:?}");
            };
            assert_eq!((error.kind(), error.message()), (expected, "why"), "{code}");
        }
    }

    #[test]
    fn the_other_events_say_nothing() {
        for kind in [
            "stt-start",
            "stt-vad-start",
            "intent-start",
            "intent-progress",
            "tts-start",
            "wake_word-start",
            "wake_word-end",
        ] {
            assert_eq!(read(kind, &json!({})), Meaning::Nothing, "{kind}");
        }
        assert_eq!(read("stt-vad-end", &json!({})), Meaning::Heard);
        assert_eq!(read("run-end", &json!(null)), Meaning::Ended);
    }
}
