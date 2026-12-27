// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Voice commands, with a simulated Remote that speaks and a simulated Home Assistant that listens.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Driver, QUIET, SWITCH, available, available_ids, event, heard, states, subscribe};
use fake_ha::{Activity, Answer, FakeHa, Pipeline, Run, Stage, VoiceScript};
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

const RUN: &str = "assist_pipeline/run";
const LIST: &str = "assist_pipeline/pipeline/list";
const UNSUBSCRIBE: &str = "unsubscribe_events";
const AUDIO: [u8; 4] = [1, 2, 3, 4];

/// Home Assistant with a pipeline that speaks and one that does not.
async fn home() -> FakeHa {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_pipelines(pipelines(), "p1");
    ha
}

fn pipelines() -> Vec<Pipeline> {
    vec![
        Pipeline::new("p1", "Home", "en"),
        Pipeline::new("p2", "Zuhause", "de").without_tts(),
    ]
}

/// The driver and a Remote that knows its entities.
async fn ready(ha: &FakeHa) -> (Driver, TestRemote) {
    let driver = Driver::start(ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    available_ids(&mut remote).await;
    (driver, remote)
}

async fn command(remote: &mut TestRemote, params: Value) -> Value {
    let command = json!({"entity_type": "voice_assistant", "entity_id": "assist", "cmd_id": "voice_start", "params": params});
    let answer = remote.request("entity_command", Some(command)).await;
    answer.expect("an answer")["code"].clone()
}

/// The type and the data of the next event of a session, which has to be this one.
async fn assistant(remote: &mut TestRemote, session: u32) -> (String, Value) {
    let event = remote.expect_event("assistant_event").await;
    let event = event.expect("an event")["msg_data"].take();
    assert_eq!(event["entity_id"], "assist");
    assert_eq!(event["session_id"], session);
    let kind = event["type"].as_str().expect("a type").to_owned();
    (kind, event["data"].clone())
}

/// Starts a session, and waits until the Remote may send its audio.
async fn listening(remote: &mut TestRemote, session: u32, mut params: Value) {
    params["session_id"] = json!(session);
    assert_eq!(command(remote, params).await, 200);
    assert_eq!(assistant(remote, session).await.0, "ready");
    let begin = remote.voice_begin(session, 1, 16000, "I16").await;
    begin.expect("sent");
}

/// Says something, and waits until Home Assistant has it.
async fn say(ha: &FakeHa, remote: &mut TestRemote, session: u32) {
    remote.voice_data(session, &AUDIO).await.expect("sent");
    let heard = |entry: &fake_ha::Entry| matches!(entry.activity, Activity::Binary { size, .. } if size == AUDIO.len());
    ha.expect("the audio", heard).await;
}

/// The code of the error that ends the session. Nothing follows it.
async fn failure(remote: &mut TestRemote, session: u32) -> (String, String) {
    let (kind, data) = assistant(remote, session).await;
    assert_eq!(kind, "error", "{data}");
    let more = remote.expect_event("assistant_event");
    let more = tokio::time::timeout(Duration::from_millis(200), more).await;
    assert!(more.is_err(), "nothing after the end: {more:?}");
    let text = |key: &str| data[key].as_str().expect("a text").to_owned();
    (text("code"), text("message"))
}

fn only_run(ha: &FakeHa) -> Run {
    let runs = ha.runs();
    assert_eq!(runs.len(), 1);
    runs[0].clone()
}

// The entity

#[tokio::test]
async fn each_pipeline_is_a_profile_of_the_voice_assistant() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    let entities = available(&mut remote).await;
    let assist = entities.iter().find(|e| e["entity_id"] == "assist");
    let assist = assist.expect("a voice assistant");
    assert_eq!(assist["entity_type"], "voice_assistant");
    assert_eq!(assist["name"]["en"], "Voice assistant (Assist)");
    assert_eq!(assist["name"]["de"], "Sprachassistent (Assist)");
    assert_eq!(assist["icon"], "uc:microphone");
    let speaks = json!(["transcription", "response_text", "response_speech"]);
    assert_eq!(assist["features"], speaks);
    let expected = json!({
        "audio_cfg": {"channels": 1, "sample_rate": 16000, "sample_format": "I16"},
        "profiles": [
            {"id": "p1", "name": "Home", "language": "en", "features": speaks},
            {"id": "p2", "name": "Zuhause", "language": "de", "features": ["transcription", "response_text"]},
        ],
        "preferred_profile": "p1",
    });
    assert_eq!(assist["options"], expected);
    common::subscribe(&mut remote, &["assist"]).await;
    let states = states(&mut remote).await;
    assert!(
        states.contains(&("assist".into(), "ON".into())),
        "{states:?}"
    );
}

#[tokio::test]
async fn the_voice_assistant_follows_the_pipelines() {
    let ha = home().await;
    ha.set_pipelines(Vec::new(), "");
    let (_driver, mut remote) = ready(&ha).await;
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);

    ha.set_pipelines(pipelines(), "p2");
    let entities = available(&mut remote).await;
    assert_eq!(entities[0]["entity_id"], "assist");
    assert_eq!(entities[0]["options"]["preferred_profile"], "p2");
    let silent = json!(["transcription", "response_text"]);
    assert_eq!(entities[0]["features"], silent);

    // One that cannot be read leaves it as it was.
    ha.answer_once(LIST, Answer::error("unknown_error", "Broken"));
    assert_eq!(available_ids(&mut remote).await, ["assist", SWITCH]);

    let deaf = vec![Pipeline::new("p1", "Home", "en").without_stt()];
    ha.set_pipelines(deaf, "p1");
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
}

#[tokio::test]
async fn the_component_does_not_decide_on_the_voice_assistant() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_pipelines(pipelines(), "p1");
    let driver = Driver::start(&ha).await;
    let mut remote = common::named_remote(&driver, Some("remote")).await;
    driver.usable().await;
    let ids = available_ids(&mut remote).await;
    assert!(ids.contains(&"assist".to_owned()), "{ids:?}");
}

/// Keeps the warnings that are logged on the thread of a test, where its driver runs.
#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for Warnings {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        *metadata.level() <= tracing::Level::WARN
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut text = String::new();
        let mut add = |field: &tracing::field::Field, value: &dyn std::fmt::Debug| {
            text.push_str(&format!(" {field}={value:?}"));
        };
        event.record(&mut add);
        self.0.lock().expect("the warnings").push(text);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// It is no entity of Home Assistant, which would refuse a subscription that names it.
#[tokio::test]
async fn a_used_voice_assistant_is_not_named_to_home_assistant_and_stays_offered() {
    let warnings = Warnings::default();
    let _logged = tracing::subscriber::set_default(warnings.clone());
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    subscribe(&mut remote, &["assist", SWITCH, "switch.gone"]).await;
    let expected = [("assist", "ON"), (SWITCH, "OFF")];
    let expected = expected.map(|(id, state)| (id.to_owned(), state.to_owned()));
    assert_eq!(states(&mut remote).await, expected);
    let followed = ha.expect_message("subscribe_entities").await;
    assert_eq!(followed["entity_ids"], json!([SWITCH, "switch.gone"]));
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    event(&mut remote, "exit_standby").await;
    assert_eq!(states(&mut remote).await, expected);
    assert_eq!(heard(&mut remote, QUIET).await, [""; 0]);
    listening(&mut remote, 8, json!({})).await;
    // The SDK warns when a list for the used entities has one that is not named for it.
    let mut warnings = warnings.0.lock().expect("the warnings").clone();
    warnings.retain(|warning| warning.contains(r#""assist""#));
    assert_eq!(warnings, [""; 0]);
}

#[tokio::test]
async fn a_voice_assistant_that_is_used_alone_stays_and_nothing_is_followed() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    subscribe(&mut remote, &["assist"]).await;
    let expected = [("assist".to_owned(), "ON".to_owned())];
    assert_eq!(states(&mut remote).await, expected);
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    event(&mut remote, "exit_standby").await;
    assert_eq!(states(&mut remote).await, expected);
    assert_eq!(heard(&mut remote, QUIET).await, [""; 0]);
    assert_eq!(ha.messages("subscribe_entities"), Vec::<Value>::new());
    assert_eq!(available_ids(&mut remote).await, ["assist", SWITCH]);
}

// A session

#[tokio::test]
async fn a_command_is_spoken_and_answered() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    let params = json!({"speech_response": true, "profile_id": "p1", "timeout": 20});
    listening(&mut remote, 8, params).await;
    let request = &ha.messages(RUN)[0];
    assert_eq!(request["start_stage"], "stt");
    assert_eq!(request["end_stage"], "tts");
    assert_eq!(request["input"], json!({"sample_rate": 16000}));
    assert_eq!(
        (&request["pipeline"], &request["timeout"]),
        (&json!("p1"), &json!(20))
    );

    say(&ha, &mut remote, 8).await;
    remote.voice_data(8, &[5, 6]).await.expect("sent");
    remote.voice_end(8).await.expect("sent");
    let heard = json!({"text": "turn on the kitchen light"});
    assert_eq!(
        assistant(&mut remote, 8).await,
        ("stt_response".into(), heard)
    );
    let answer = json!({"success": true, "text": "Turned on the light"});
    assert_eq!(
        assistant(&mut remote, 8).await,
        ("text_response".into(), answer)
    );
    let (kind, speech) = assistant(&mut remote, 8).await;
    assert_eq!(kind, "speech_response");
    let server = ha.url().replace("ws://", "http://");
    let server = server.trim_end_matches("/api/websocket");
    assert_eq!(speech["url"], format!("{server}/api/tts_proxy/fake.mp3"));
    assert_eq!(speech["mime_type"], "audio/mpeg");
    assert_eq!(assistant(&mut remote, 8).await.0, "finished");

    let run = only_run(&ha);
    assert_eq!(run.audio, [1, 2, 3, 4, 5, 6]);
    assert!(run.finished);
    // The run has ended by itself.
    tokio::time::sleep(QUIET).await;
    assert!(ha.messages(UNSUBSCRIBE).is_empty());
}

#[tokio::test]
async fn a_command_without_parameters_uses_the_defaults() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    listening(&mut remote, 8, json!({})).await;
    let request = &ha.messages(RUN)[0];
    assert_eq!(request["end_stage"], "intent");
    assert_eq!(request["timeout"], 30);
    assert!(request.get("pipeline").is_none());

    // Home Assistant hears the end before the Remote does.
    say(&ha, &mut remote, 8).await;
    ha.end_speech();
    assert_eq!(assistant(&mut remote, 8).await.0, "stt_response");
    assert_eq!(assistant(&mut remote, 8).await.0, "text_response");
    assert_eq!(assistant(&mut remote, 8).await.0, "finished");
}

#[tokio::test]
async fn a_refused_run_is_an_error_of_the_session() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    let params = json!({"session_id": 8, "profile_id": "gone"});
    assert_eq!(command(&mut remote, params).await, 200);
    let (code, message) = failure(&mut remote, 8).await;
    assert_eq!(code, "SERVICE_UNAVAILABLE");
    assert!(message.contains("Pipeline not found: id=gone"), "{message}");
}

#[tokio::test]
async fn a_failed_run_ends_with_its_error_only() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    let failing = |stage, code: &str| VoiceScript {
        failure: Some((stage, code.into(), "Why".into())),
        ..VoiceScript::default()
    };
    ha.set_voice(failing(Stage::Stt, "stt-stream-failed"));
    listening(&mut remote, 8, json!({})).await;
    remote.voice_end(8).await.expect("sent");
    let expected = ("UNEXPECTED_ERROR".to_owned(), "Why".to_owned());
    assert_eq!(failure(&mut remote, 8).await, expected);

    ha.set_voice(failing(Stage::Intent, "intent-failed"));
    listening(&mut remote, 9, json!({})).await;
    remote.voice_end(9).await.expect("sent");
    assert_eq!(assistant(&mut remote, 9).await.0, "stt_response");
    assert_eq!(failure(&mut remote, 9).await.0, "INTENT_FAILED");

    // The time limit of Home Assistant: its error follows the end of the run.
    listening(&mut remote, 10, json!({})).await;
    ha.time_out_runs();
    assert_eq!(failure(&mut remote, 10).await.0, "TIMEOUT");
}

// A session that is given up

#[tokio::test]
async fn a_remote_that_is_gone_while_the_user_speaks_cancels_the_run() {
    let ha = home().await;
    let (driver, mut remote) = ready(&ha).await;
    let _other = driver.remote().await;
    listening(&mut remote, 8, json!({})).await;
    say(&ha, &mut remote, 8).await;
    let run = ha.messages(RUN)[0]["id"].clone();
    remote.close().await;
    let cancelled = ha.expect_message(UNSUBSCRIBE).await;
    assert_eq!(cancelled["subscription"], run);
}

#[tokio::test]
async fn a_command_that_was_spoken_is_carried_out_without_the_remote() {
    let ha = home().await;
    ha.take_time();
    let (driver, mut remote) = ready(&ha).await;
    let _other = driver.remote().await;
    listening(&mut remote, 8, json!({})).await;
    say(&ha, &mut remote, 8).await;
    remote.voice_end(8).await.expect("sent");
    let end = |entry: &fake_ha::Entry| matches!(entry.activity, Activity::Binary { size: 0, .. });
    ha.expect("the end of the audio", end).await;
    remote.close().await;
    tokio::time::sleep(QUIET).await;
    assert!(ha.messages(UNSUBSCRIBE).is_empty());
    assert!(!only_run(&ha).finished);
    ha.end_speech();
    assert!(only_run(&ha).finished);
}

// The connection

#[tokio::test]
async fn a_lost_connection_ends_the_session() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    listening(&mut remote, 8, json!({})).await;
    ha.drop_connections();
    let (kind, data) = assistant(&mut remote, 8).await;
    assert_eq!(kind, "error");
    assert_eq!(data["code"], "SERVICE_UNAVAILABLE");
}

#[tokio::test]
async fn a_voice_command_with_the_wake_up_waits_for_the_connection() {
    let ha = home().await;
    let (_driver, mut remote) = ready(&ha).await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.hold("auth");
    event(&mut remote, "exit_standby").await;
    assert_eq!(command(&mut remote, json!({"session_id": 8})).await, 200);
    tokio::time::sleep(Duration::from_millis(100)).await;
    ha.release("auth");
    assert_eq!(assistant(&mut remote, 8).await.0, "ready");
    remote.voice_end(8).await.expect("sent");
    assert_eq!(assistant(&mut remote, 8).await.0, "stt_response");
}

#[tokio::test]
async fn a_voice_command_without_home_assistant_ends_after_five_seconds() {
    let ha = home().await;
    let (driver, _remote) = ready(&ha).await;
    let patient = TestRemote::builder(driver.address).timeout(Duration::from_secs(8));
    let mut patient = patient.connect().await.expect("connected");
    ha.refuse_connections(true);
    ha.drop_connections();
    ha.expect_end().await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let start = tokio::time::Instant::now();
    assert_eq!(command(&mut patient, json!({"session_id": 8})).await, 200);
    let (kind, data) = assistant(&mut patient, 8).await;
    assert_eq!(
        (kind.as_str(), &data["code"]),
        ("error", &json!("SERVICE_UNAVAILABLE"))
    );
    assert!(start.elapsed() >= Duration::from_millis(4900));
}
