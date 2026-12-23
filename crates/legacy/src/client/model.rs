// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! HA WebSocket data structure definitions for JSON serialization & deserialization.

use crate::errors::ServiceError;
use derive_builder::Builder;
use derive_more::Constructor;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use std::time::Instant;
use tokio::sync::oneshot;
use uc_api::{BrowseMediaItem, MediaClass, MediaContentType};

/// Internal message for handling a received WebSocket response message
#[derive(Debug)]
#[allow(dead_code)] // id not yet used
pub(super) struct ResponseMsg {
    /// Message ID
    pub id: u32,
    pub success: bool,
    /// JSON response message
    pub msg: serde_json::Value,
}

pub(super) struct OpenRequest {
    /// Tokio oneshot sender to notify the waiting receiver with the response message code.
    pub tx: Option<oneshot::Sender<ResponseMsg>>,
    /// Timestamp when the request was sent.
    pub ts: Instant,
}

impl OpenRequest {
    pub fn new(tx: oneshot::Sender<ResponseMsg>) -> Self {
        Self {
            tx: Some(tx),
            ts: Instant::now(),
        }
    }
}

#[allow(dead_code)]
pub(super) struct AssistSession {
    /// HA message request ID.
    pub req_id: u32,
    pub entity_id: String,
    /// Remote audio session ID.
    pub session_id: u32,
    /// HA audio chunk handler ID for binary WS messages.
    pub stt_binary_handler_id: Option<u8>,
    /// Timestamp when the session was opened.
    pub ts: Instant,
    /// Flag indicating whether the `run-end` event was received from HA.
    pub run_end: Option<Instant>,
    /// Last received error event from HA.
    pub error: Option<EventError>,
}

impl AssistSession {
    pub fn new(req_id: u32, entity_id: String, session_id: u32) -> Self {
        Self {
            req_id,
            entity_id,
            session_id,
            stt_binary_handler_id: None,
            ts: Instant::now(),
            run_end: None,
            error: None,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct CallServiceMsg {
    pub id: u32,
    #[serde(rename = "type")]
    pub msg_type: String,
    pub domain: String,
    pub service: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_data: Option<serde_json::Value>,
    pub target: Target,
}

#[derive(Debug, Serialize)]
pub(super) struct Target {
    pub entity_id: String,
}

/// Home Assistant entity event message.
#[derive(Debug, Deserialize)]
pub(super) struct Event {
    //pub event_type: String,  // not used, we only listen to `state_changed`
    pub data: EventData,
    /// Time the event was fired, on the clock of the Home Assistant server.
    pub time_fired: Option<String>,
    // other properties omitted, not required
}

#[derive(Debug, Deserialize)]
pub(super) struct EventData {
    pub entity_id: String,
    pub new_state: EventState,
}

#[derive(Debug, Deserialize)]
pub(super) struct EventState {
    pub state: String,
    pub attributes: Option<serde_json::Map<String, serde_json::Value>>,
}

/// Home Assistant assist pipeline event message.
///
/// A separate event definition is required from [Event] because of different properties: `event_type` vs `type` in the `event` object.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
pub enum AssistPipelineEvent {
    /// Start of pipeline run. Always emitted.
    #[serde(rename = "run-start")]
    RunStart { data: RunStart },
    /// End of pipeline run. Always emitted.
    #[serde(rename = "run-end")]
    RunEnd,
    /// Start of wake word detection
    #[serde(rename = "wake_word-start")]
    WakeWordStart, // payload omitted
    /// End of wake word detection
    #[serde(rename = "wake_word-end")]
    WakeWordEnd, // payload omitted
    /// Start of speech to text
    #[serde(rename = "stt-start")]
    SttStart { data: SttStart },
    /// Start of voice command
    #[serde(rename = "stt-vad-start")]
    SttVadStart, // payload omitted
    /// End of voice command
    #[serde(rename = "stt-vad-end")]
    SttVadEnd, // payload omitted
    /// End of speech to text
    #[serde(rename = "stt-end")]
    SttEnd { data: SttEnd },
    /// Start of intent recognition. Always emitted.
    #[serde(rename = "intent-start")]
    IntentStart { data: IntentStart },
    /// Intermediate update of intent recognition
    #[serde(rename = "intent-progress")]
    IntentProgress, // payload omitted
    /// End of intent recognition. Always emitted.
    #[serde(rename = "intent-end")]
    IntentEnd { data: IntentEnd },
    /// Start of text to speech
    #[serde(rename = "tts-start")]
    TtsStart { data: TtsStart },
    /// End of text to speech
    #[serde(rename = "tts-end")]
    TtsEnd { data: TtsEnd },
    /// Error in pipeline
    #[serde(rename = "error")]
    Error { data: EventError },
}

/// Start of pipeline run
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct RunStart {
    pub pipeline: String,
    #[serde(default = "default_pipeline_language")]
    pub language: String,
    // not sure if optional, not clear from HA docs
    pub runner_data: Option<RunnerData>,
    pub tts_output: Option<TtsOutput>,
}

fn default_pipeline_language() -> String {
    "en".to_string()
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct SttStart {
    pub engine: String,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct TtsEnd {
    // documentation mismatch in HA: better make it optional
    pub tts_output: Option<TtsOutput>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct RunnerData {
    /// The prefix to send speech data over.
    pub stt_binary_handler_id: u8,
    /// The max run time for the whole pipeline.
    pub timeout: u16,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct TtsOutput {
    pub token: String,
    pub url: String,
    pub mime_type: String,
    pub stream_response: Option<bool>,
    pub media_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SttEnd {
    pub stt_output: Option<SttOutput>,
}

#[derive(Debug, Deserialize)]
pub struct SttOutput {
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct IntentStart {
    pub conversation_id: Option<String>,
    pub device_id: Option<String>,
    pub engine: String,
    pub language: String,
    pub intent_input: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct IntentEnd {
    pub processed_locally: Option<bool>,
    pub intent_output: Option<IntentOutput>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct IntentOutput {
    pub conversation_id: Option<String>,
    pub continue_conversation: Option<bool>,
    pub response: Option<ConversationResponse>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct ConversationResponse {
    pub response_type: ResponseType,
    pub language: String,
    pub speech: Option<serde_json::Value>,
}

#[derive(Debug, Copy, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseType {
    #[default]
    Unknown,
    ActionDone,
    QueryAnswer,
    Error,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct TtsStart {
    pub engine: String,
    pub language: String,
    pub voice: String,
    pub tts_input: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Copy, Clone, Default, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum StartStage {
    WakeWord,
    #[default]
    Stt,
    Intent,
    Tts,
}

#[derive(Debug, Copy, Clone, Default, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum EndStage {
    Stt,
    #[default]
    Intent,
    Tts,
}

/// Home Assistant `assist_pipeline/*` request.
///
/// See <https://github.com/home-assistant/core/blob/dev/homeassistant/components/assist_pipeline/websocket_api.py>
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
pub(super) enum AssistPipelineRequest {
    #[serde(rename = "assist_pipeline/pipeline/list")]
    GetPipelines(AssistPipelineMsg),
    #[serde(rename = "assist_pipeline/run")]
    Run(RunAssistPipeline),
    #[serde(rename = "assist_pipeline/language/list")]
    GetLanguages(AssistPipelineMsg),
    #[serde(rename = "assist_pipeline/device/list")]
    GetDevices(AssistPipelineMsg),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GetPipelinesResult {
    pub pipelines: Vec<AssistPipelineCfg>,
    pub preferred_pipeline: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AssistPipelineCfg {
    pub id: String,
    pub language: String,
    pub name: String,
    pub stt_engine: Option<String>,
    pub tts_engine: Option<String>,
}

/// See <https://developers.home-assistant.io/docs/voice/pipelines/>
#[derive(Builder, Debug, Serialize)]
pub(super) struct RunAssistPipeline {
    /// Message request ID.
    id: u32,
    /// The first stage to run.
    #[builder(default)]
    start_stage: StartStage,
    /// The last stage to run.
    #[builder(default)]
    end_stage: EndStage,
    /// Depends on start_stage
    input: serde_json::Value,
    /// Optional. ID of the pipeline (use `assist_pipeline/pipeline/list` to get names).
    #[builder(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pipeline: Option<String>,
    /// Optional. [Unique id for conversation](https://developers.home-assistant.io/docs/intent_conversation_api#conversation-id).
    #[builder(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation_id: Option<String>,
    /// Optional. Device ID from Home Assistant's device registry of the device that is starting the pipeline.
    #[builder(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    device_id: Option<String>,
    /// Optional. Number of seconds before pipeline times out (default: 300).
    #[builder(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout: Option<u16>,
}

/// Simple request message without payload.
#[derive(Debug, Constructor, Serialize)]
pub(super) struct AssistPipelineMsg {
    /// Message request ID.
    pub id: u32,
}

// --- Home Assistant specific media browsing messages ---

#[skip_serializing_none]
#[derive(Debug, Serialize)]
pub(super) struct HaBrowseMediaMsg {
    pub id: u32,
    #[serde(rename = "type")]
    pub msg_type: String,
    pub entity_id: String,
    pub media_content_id: Option<String>,
    pub media_content_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct HaBrowseMediaResponse {
    #[allow(unused)]
    pub id: u32,
    #[serde(default, deserialize_with = "best_effort_bool")]
    pub success: bool,
    pub result: Option<HaBrowseMediaResult>,
    pub error: Option<ResultError>,
}

#[skip_serializing_none]
#[derive(Debug, Serialize)]
pub(super) struct HaSearchMediaMsg {
    pub id: u32,
    /// Search request: "media_player/search_media" | "media_source/search_media"
    #[serde(rename = "type")]
    pub msg_type: String,
    /// Required for "media_player/search_media", optional for "media_source/search_media"
    pub entity_id: Option<String>,
    pub search_query: String,
    pub media_content_id: Option<String>,
    pub media_content_type: Option<String>,
    pub media_filter_classes: Option<Vec<MediaClass>>,
}

#[derive(Debug, Deserialize)]
pub struct HaSearchMediaResponse {
    #[allow(unused)]
    pub id: u32,
    #[serde(default, deserialize_with = "best_effort_bool")]
    pub success: bool,
    pub result: Option<HaSearchMediaResult>,
    pub error: Option<ResultError>,
}

#[derive(Debug, Deserialize)]
pub struct HaSearchMediaResult {
    pub result: Option<Vec<HaBrowseMediaResult>>,
}

#[derive(Debug, Deserialize)]
pub struct ResultError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct HaBrowseMediaResult {
    // title should be mandatory, but some integrations send null!
    pub title: Option<String>,
    pub media_class: Option<String>,
    pub media_content_type: Option<String>,
    pub media_content_id: String,
    pub children_media_class: Option<String>,
    // Workaround for some bad behaving HA integrations sending back "can_play: ''"
    #[serde(default, deserialize_with = "best_effort_bool")]
    pub can_play: bool,
    #[serde(default, deserialize_with = "best_effort_bool")]
    pub can_expand: bool,
    #[serde(default, deserialize_with = "best_effort_bool")]
    pub can_search: bool,
    pub children: Option<Vec<HaBrowseMediaResult>>,
    pub thumbnail: Option<String>,
}

impl From<HaBrowseMediaResult> for BrowseMediaItem {
    fn from(m: HaBrowseMediaResult) -> Self {
        BrowseMediaItem {
            media_id: m.media_content_id,
            title: m.title.unwrap_or_default(),
            subtitle: None,
            artist: None,
            album: None,
            media_class: map_ha_class_to_uc(m.media_class.as_deref()),
            media_type: map_ha_type_to_uc(m.media_content_type.as_deref()),
            can_browse: if m.can_expand { Some(true) } else { None },
            can_play: if m.can_play { Some(true) } else { None },
            can_search: if m.can_search { Some(true) } else { None },
            thumbnail: if let Some(t) = &m.thumbnail
                && t.is_empty()
            {
                None
            } else {
                m.thumbnail
            },
            duration: None,
            items: None,
        }
    }
}

fn map_ha_class_to_uc(ha_class: Option<&str>) -> Option<MediaClass> {
    // https://github.com/home-assistant/core/blob/cb6d86f86dbe45feb9c2502e0fb61489d1c92cb6/homeassistant/components/media_player/const.py#L75
    ha_class.map(|ha_class| match ha_class {
        "album" => MediaClass::Album,
        "app" => MediaClass::App,
        "artist" => MediaClass::Artist,
        "channel" => MediaClass::Channel,
        "composer" => MediaClass::Composer,
        "directory" => MediaClass::Directory,
        "episode" => MediaClass::Episode,
        "game" => MediaClass::Game,
        "genre" => MediaClass::Genre,
        "image" => MediaClass::Image,
        "movie" => MediaClass::Movie,
        "music" => MediaClass::Music,
        "playlist" => MediaClass::Playlist,
        "podcast" => MediaClass::Podcast,
        "radio" => MediaClass::Radio, // not defined in HA MediaClass, but might be returned as a custom class
        "season" => MediaClass::Season,
        "track" => MediaClass::Track,
        "tv_show" => MediaClass::TvShow,
        "url" => MediaClass::Url,
        "video" => MediaClass::Video,
        t => MediaClass::Other(t.to_string()),
    })
}

fn map_ha_type_to_uc(ha_type: Option<&str>) -> Option<MediaContentType> {
    // https://github.com/home-assistant/core/blob/cb6d86f86dbe45feb9c2502e0fb61489d1c92cb6/homeassistant/components/media_player/const.py#L100
    // Attention: an empty media content type may not be omitted, otherwise some HA integrations will fail when performing a follow-up browse/search!
    ha_type.map(|ha_type| match ha_type {
        "album" => MediaContentType::Album,
        "app" => MediaContentType::App,
        "apps" => MediaContentType::Apps,
        "artist" => MediaContentType::Artist,
        "channel" => MediaContentType::Channel,
        "channels" => MediaContentType::Channels,
        "composer" => MediaContentType::Composer,
        "episode" => MediaContentType::Episode,
        "game" => MediaContentType::Game,
        "genre" => MediaContentType::Genre,
        "image" => MediaContentType::Image,
        "movie" => MediaContentType::Movie,
        "music" => MediaContentType::Music,
        "playlist" => MediaContentType::Playlist,
        "podcast" => MediaContentType::Podcast,
        "radio" => MediaContentType::Radio, // not defined in HA MediaType, but might be returned as a custom type
        "season" => MediaContentType::Season,
        "track" => MediaContentType::Track,
        "tv_show" => MediaContentType::TvShow, // Attention: this is for consistent mapping! The HA `tvshow` is mapped to the `Other` variant
        "url" => MediaContentType::Url,
        "video" => MediaContentType::Video,
        t => MediaContentType::Other(t.to_string()),
    })
}

pub fn transform_media_error(error: ResultError) -> ServiceError {
    match error.code.as_str() {
        "entity_not_found" => ServiceError::NotFound(error.message),
        "invalid_format" | "service_validation_error" => ServiceError::BadRequest(error.message),
        "not_supported" => ServiceError::ServiceUnavailable(error.message),
        "unknown_error"
            if {
                let msg = error.message.to_lowercase();
                msg.contains("media not found") || msg.contains("invalid path")
            } =>
        {
            ServiceError::NotFound(error.message)
        }
        "home_assistant_error"
            if {
                let msg = error.message.to_lowercase();
                msg.contains("media content type must be one of")
            } =>
        {
            ServiceError::BadRequest(error.message)
        }
        code => ServiceError::InternalServerError(format!("{code}: {}", error.message)),
    }
}

fn best_effort_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrStrOrInt {
        Bool(bool),
        Int(i64),
        Str(String),
    }

    match BoolOrStrOrInt::deserialize(deserializer)? {
        BoolOrStrOrInt::Bool(b) => Ok(b),
        BoolOrStrOrInt::Int(1) => Ok(true),
        BoolOrStrOrInt::Int(_) => Ok(false),
        BoolOrStrOrInt::Str(s) => Ok(matches!(s.to_lowercase().as_str(), "1" | "true")),
    }
}

#[cfg(test)]
mod tests {
    use super::HaBrowseMediaResult;
    use serde::Deserialize;
    use serde_json::json;

    // Minimal wrapper to test the deserializer via serde_json
    #[derive(Debug, Deserialize)]
    struct Wrapper {
        #[serde(deserialize_with = "super::best_effort_bool")]
        value: bool,
    }

    fn parse(json: &str) -> Result<bool, serde_json::Error> {
        serde_json::from_str::<Wrapper>(&format!(r#"{{"value": {json}}}"#)).map(|w| w.value)
    }

    // --- Native booleans ---

    #[test]
    fn test_best_effort_bool_true() {
        assert!(parse("true").unwrap());
    }

    #[test]
    fn test_best_effort_bool_false() {
        assert!(!parse("false").unwrap());
    }

    // --- Integers ---

    #[test]
    fn test_best_effort_bool_with_int_one() {
        assert!(parse("1").unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_int_zero() {
        assert!(!parse("0").unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_int_invalid() {
        assert!(!parse("2").unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_int_negative() {
        assert!(!parse("-1").unwrap());
    }

    // --- String: truthy ---

    #[test]
    fn test_best_effort_bool_with_str_true() {
        assert!(parse(r#""true""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_one() {
        assert!(parse(r#""1""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_uppercase_true() {
        // case-sensitive: "True" is not handled
        assert!(parse(r#""True""#).unwrap());
    }

    // --- String: falsy ---

    #[test]
    fn test_best_effort_bool_with_str_false() {
        assert!(!parse(r#""false""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_zero() {
        assert!(!parse(r#""0""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_empty() {
        assert!(!parse(r#""""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_uppercase_false() {
        assert!(!parse(r#""False""#).unwrap());
    }

    // --- String: invalid, maps to false  ---

    #[test]
    fn test_best_effort_bool_with_str_invalid_word() {
        assert!(!parse(r#""yes""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_invalid_no() {
        assert!(!parse(r#""no""#).unwrap());
    }

    #[test]
    fn test_best_effort_bool_with_str_whitespace() {
        assert!(!parse(r#"" ""#).unwrap());
    }

    // --- Wrong types ---

    #[test]
    fn test_best_effort_bool_with_null() {
        assert!(parse("null").is_err());
    }

    #[test]
    fn test_best_effort_bool_with_float() {
        assert!(parse("1.0").is_err());
    }

    #[test]
    fn test_best_effort_bool_with_array() {
        assert!(parse("[]").is_err());
    }

    #[test]
    fn test_best_effort_bool_with_object() {
        assert!(parse("{}").is_err());
    }

    // ---

    #[test]
    fn deserialize_ha_browse_media_result_with_invalid_bools_uses_default() {
        let msg = json!(
            {
              "title": "Albums",
              "media_class": "album",
              "media_content_type": "album",
              "media_content_id": "",
              "children_media_class": "album",
              "can_play": "",
              "can_expand": 0,
              "can_search": "False",
              "thumbnail": null,
              "not_shown": 0,
            }
        );

        let result: HaBrowseMediaResult = serde_json::from_value(msg).unwrap();
        assert!(!result.can_play);
        assert!(!result.can_expand);
        assert!(!result.can_search);
    }
}
