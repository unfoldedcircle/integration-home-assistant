// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The Assist pipelines and their runs.

use fake_ha::{Activity, FakeHa, Pipeline, Stage, VoiceScript};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::client::{Client, error, result_of};

const RUN: &str = "assist_pipeline/run";

async fn home() -> FakeHa {
    let ha = FakeHa::start().await;
    ha.set_pipelines(
        vec![
            Pipeline::new("p1", "Home", "en"),
            Pipeline::new("p2", "Quiet", "de").without_tts(),
            Pipeline::new("p3", "Text", "en").without_stt(),
        ],
        "p1",
    );
    ha
}

fn run_to(end: &str) -> Value {
    json!({"start_stage": "stt", "end_stage": end, "input": {"sample_rate": 16000}, "timeout": 30})
}

/// Starts a run and returns its identifier and the content of `run-start`.
async fn start(client: &mut Client, request: Value) -> (u64, Value) {
    let id = client.ask(RUN, request).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    let run = pipeline_event(client, id, "run-start").await;
    let start = pipeline_event(client, id, "stt-start").await;
    assert_eq!(
        start,
        json!({
            "engine": "stt.fake",
            "metadata": {
                "language": run["language"],
                "format": "wav",
                "codec": "pcm",
                "bit_rate": 16,
                "sample_rate": 16000,
                "channel": 1,
            },
            "audio_processing": {
                "requires_external_vad": true,
                "prefers_auto_gain_enabled": true,
                "prefers_noise_reduction_enabled": true,
            },
        })
    );
    (id, run)
}

async fn pipeline_event(client: &mut Client, id: u64, kind: &str) -> Value {
    let mut event = client.event(id).await;
    assert_eq!(event["type"], kind);
    assert!(event["timestamp"].is_string());
    assert_eq!(event.as_object().map(serde_json::Map::len), Some(3));
    event["data"].take()
}

async fn send_audio(client: &mut Client, message: &[u8]) {
    client.send_frame(Message::binary(message.to_vec())).await;
}

/// Sends audio, then the empty message that ends it before Home Assistant heard a silence.
async fn speak(client: &mut Client, id: u64, handler: u8) {
    send_audio(client, &[handler, 1, 2, 3, 4]).await;
    let begin = pipeline_event(client, id, "stt-vad-start").await;
    assert_eq!(begin, json!({"timestamp": 0}));
    send_audio(client, &[handler, 5, 6]).await;
    send_audio(client, &[handler]).await;
}

/// The types of the events up to `run-end`.
async fn rest(client: &mut Client, id: u64) -> Vec<String> {
    let mut kinds = Vec::new();
    loop {
        let event = client.event(id).await;
        let kind = event["type"].as_str().expect("a type").to_owned();
        if kind == "run-end" {
            assert_eq!(event["data"], Value::Null);
            return kinds;
        }
        kinds.push(kind);
    }
}

#[tokio::test]
async fn the_pipelines_are_listed() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let list = client
        .request("assist_pipeline/pipeline/list", json!({}))
        .await;
    assert_eq!(list["preferred_pipeline"], "p1");
    assert_eq!(list["pipelines"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        list["pipelines"][1],
        json!({
            "conversation_engine": "conversation.home_assistant",
            "conversation_language": "de",
            "id": "p2",
            "language": "de",
            "name": "Quiet",
            "stt_engine": "stt.fake",
            "stt_language": "de",
            "tts_engine": null,
            "tts_language": null,
            "tts_voice": null,
            "wake_word_entity": null,
            "wake_word_id": null,
            "prefer_local_intents": false,
        })
    );
}

#[tokio::test]
async fn a_run_to_the_spoken_answer_has_every_event() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let (id, run) = start(&mut client, run_to("tts")).await;
    let conversation = &run["conversation_id"];
    assert!(conversation.is_string());
    let runner = json!({"stt_binary_handler_id": 1, "timeout": 30});
    assert_eq!(
        run,
        json!({
            "pipeline": "p1",
            "language": "en",
            "conversation_id": conversation,
            "runner_data": runner,
            "tts_output": {
                "token": "fake.mp3",
                "url": "/api/tts_proxy/fake.mp3",
                "mime_type": "audio/mpeg",
                "stream_response": false,
            },
        })
    );
    speak(&mut client, id, 1).await;

    let heard = pipeline_event(&mut client, id, "stt-end").await;
    let text = "turn on the kitchen light";
    assert_eq!(heard, json!({"stt_output": {"text": text}}));
    let intent = pipeline_event(&mut client, id, "intent-start").await;
    assert_eq!(
        intent,
        json!({
            "engine": "conversation.home_assistant",
            "language": "en",
            "intent_input": text,
            "conversation_id": conversation,
            "device_id": null,
            "satellite_id": null,
            "prefer_local_intents": false,
        })
    );
    let progress = pipeline_event(&mut client, id, "intent-progress").await;
    let delta = json!({"role": "assistant", "content": "Turned on the light"});
    assert_eq!(progress, json!({"chat_log_delta": delta}));
    let answer = pipeline_event(&mut client, id, "intent-end").await;
    let speech = json!({"plain": {"speech": "Turned on the light", "extra_data": null}});
    assert_eq!(
        answer,
        json!({
            "processed_locally": true,
            "intent_output": {
                "response": {
                    "speech": speech,
                    "card": {},
                    "language": "en",
                    "response_type": "action_done",
                    "data": {"success": [], "failed": []},
                },
                "conversation_id": conversation,
                "continue_conversation": false,
            },
        })
    );
    let speech = pipeline_event(&mut client, id, "tts-start").await;
    assert_eq!(
        speech,
        json!({
            "engine": "tts.fake",
            "language": "en",
            "voice": null,
            "tts_input": "Turned on the light",
            "acknowledge_override": false,
        })
    );
    let speech = pipeline_event(&mut client, id, "tts-end").await;
    assert_eq!(
        speech,
        json!({"tts_output": {
            "media_id": "media-source://tts/-stream-/fake.mp3",
            "token": "fake.mp3",
            "url": "/api/tts_proxy/fake.mp3",
            "mime_type": "audio/mpeg",
        }})
    );
    assert_eq!(rest(&mut client, id).await, [""; 0]);

    let run = &ha.runs()[0];
    assert_eq!(run.audio, [1, 2, 3, 4, 5, 6]);
    assert!(run.finished);
    let audio = |entry: &fake_ha::Entry| matches!(entry.activity, Activity::Binary { .. });
    let first = ha.expect("audio", audio).await;
    let expected = Activity::Binary {
        handler: Some(1),
        size: 4,
    };
    assert_eq!(first.activity, expected);
}

#[tokio::test]
async fn a_run_can_end_before_the_spoken_answer() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let mut request = run_to("intent");
    request["pipeline"] = "p2".into();
    let (id, run) = start(&mut client, request).await;
    assert_eq!(run["pipeline"], "p2");
    speak(&mut client, id, 1).await;
    let events = ["stt-end", "intent-start", "intent-progress", "intent-end"];
    assert_eq!(rest(&mut client, id).await, events);
}

#[tokio::test]
async fn a_failure_ends_the_run_in_its_stage() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    for (handler, stage, before) in [
        (1, Stage::Stt, vec![]),
        (2, Stage::Intent, vec!["stt-end", "intent-start"]),
    ] {
        ha.set_voice(VoiceScript {
            failure: Some((stage, "some-code".into(), "Some text".into())),
            ..VoiceScript::default()
        });
        let (id, _) = start(&mut client, run_to("tts")).await;
        speak(&mut client, id, handler).await;
        for kind in before {
            pipeline_event(&mut client, id, kind).await;
        }
        let failure = pipeline_event(&mut client, id, "error").await;
        let expected = json!({"code": "some-code", "message": "Some text"});
        assert_eq!(failure, expected);
        pipeline_event(&mut client, id, "run-end").await;
    }
    client.nothing_more().await;
}

#[tokio::test]
async fn an_answer_can_say_that_nothing_was_understood() {
    let ha = home().await;
    ha.set_voice(VoiceScript {
        response_type: "error".into(),
        ..VoiceScript::default()
    });
    let mut client = Client::connect(&ha).await;
    let (id, _) = start(&mut client, run_to("intent")).await;
    speak(&mut client, id, 1).await;
    for kind in ["stt-end", "intent-start", "intent-progress"] {
        pipeline_event(&mut client, id, kind).await;
    }
    let answer = pipeline_event(&mut client, id, "intent-end").await;
    let response = &answer["intent_output"]["response"];
    assert_eq!(response["response_type"], "error");
    assert_eq!(response["data"], json!({"code": "no_intent_match"}));
}

#[tokio::test]
async fn a_run_that_times_out_ends_before_its_error() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let (id, _) = start(&mut client, run_to("tts")).await;
    ha.time_out_runs();
    pipeline_event(&mut client, id, "run-end").await;
    let failure = pipeline_event(&mut client, id, "error").await;
    let text = "Timeout running pipeline";
    assert_eq!(failure, json!({"code": "timeout", "message": text}));
}

#[tokio::test]
async fn handlers_count_for_each_connection_and_others_are_ignored() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    for handler in [1, 2] {
        let (id, run) = start(&mut client, run_to("intent")).await;
        let runner = &run["runner_data"];
        assert_eq!(runner["stt_binary_handler_id"], handler);
        send_audio(&mut client, &[9, 1, 2]).await;
        client.nothing_more().await;
        speak(&mut client, id, handler).await;
        rest(&mut client, id).await;
        // The run is over.
        send_audio(&mut client, &[handler, 1]).await;
        client.nothing_more().await;
    }
    let mut other = Client::connect(&ha).await;
    let (_, run) = start(&mut other, run_to("intent")).await;
    assert_eq!(run["runner_data"]["stt_binary_handler_id"], 1);
}

#[tokio::test]
async fn a_run_that_cannot_start_is_refused() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    for (pipeline, expected) in [
        (
            "p9",
            error("pipeline-not-found", "Pipeline not found: id=p9"),
        ),
        (
            "p2",
            error(
                "validation-error",
                "the pipeline does not support text-to-speech",
            ),
        ),
        (
            "p3",
            error(
                "validation-error",
                "the pipeline does not support speech-to-text",
            ),
        ),
    ] {
        let mut request = run_to("tts");
        request["pipeline"] = pipeline.into();
        assert_eq!(client.refused(RUN, request).await, expected);
    }
    let incomplete = json!({"start_stage": "stt", "end_stage": "tts", "input": {}});
    for request in [incomplete, run_to("nonsense")] {
        let (code, _) = client.refused(RUN, request).await;
        assert_eq!(code, "invalid_format");
    }
    assert!(ha.runs().is_empty());
}

#[tokio::test]
async fn the_end_of_the_speech_is_heard_while_the_client_still_sends() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let (id, _) = start(&mut client, run_to("intent")).await;
    send_audio(&mut client, &[&[1], [0; 640].as_slice()].concat()).await;
    pipeline_event(&mut client, id, "stt-vad-start").await;
    ha.end_speech();
    let end = pipeline_event(&mut client, id, "stt-vad-end").await;
    assert_eq!(end, json!({"timestamp": 20}));
    let events = ["stt-end", "intent-start", "intent-progress", "intent-end"];
    assert_eq!(rest(&mut client, id).await, events);

    // What the client sends until it knows is ignored.
    send_audio(&mut client, &[1, 1, 2]).await;
    send_audio(&mut client, &[1]).await;
    client.nothing_more().await;
    assert_eq!(ha.runs()[0].audio.len(), 640);
}

#[tokio::test]
async fn a_run_ends_with_its_subscription() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let (open, _) = start(&mut client, run_to("tts")).await;
    let (finished, _) = start(&mut client, run_to("stt")).await;
    speak(&mut client, finished, 2).await;
    assert_eq!(rest(&mut client, finished).await, ["stt-end"]);

    let unsubscribe = "unsubscribe_events";
    let end = json!({"subscription": open});
    let ended = client.request(unsubscribe, end.clone()).await;
    assert_eq!(ended, Value::Null);
    assert_eq!(rest(&mut client, open).await, [""; 0]);
    assert!(ha.runs()[0].finished);
    let unknown = client.refused(unsubscribe, end).await;
    assert_eq!(unknown, error("not_found", "Subscription not found."));

    let end = json!({"subscription": finished});
    assert_eq!(client.request(unsubscribe, end).await, Value::Null);
    client.nothing_more().await;
}

#[tokio::test]
async fn a_conversation_goes_on_with_a_known_identifier() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let (_, first) = start(&mut client, run_to("intent")).await;
    let known = &first["conversation_id"];
    for (wanted, kept) in [
        (known.clone(), true),
        (json!("my conversation"), true),
        (json!("01ARZ3NDEKTSV4RRFFQ69G5FAV"), false),
        (Value::Null, false),
    ] {
        let mut request = run_to("intent");
        request["conversation_id"] = wanted.clone();
        let (_, run) = start(&mut client, request).await;
        let conversation = &run["conversation_id"];
        assert!(conversation.is_string());
        assert_eq!(*conversation == wanted, kept, "{wanted}: {conversation}");
    }
}

#[tokio::test]
async fn the_device_is_named_and_an_empty_answer_is_not_spoken() {
    let ha = home().await;
    ha.set_voice(VoiceScript {
        answer: String::new(),
        ..VoiceScript::default()
    });
    let mut client = Client::connect(&ha).await;
    let mut request = run_to("tts");
    request["device_id"] = "remote".into();
    let (id, _) = start(&mut client, request).await;
    speak(&mut client, id, 1).await;
    pipeline_event(&mut client, id, "stt-end").await;
    let intent = pipeline_event(&mut client, id, "intent-start").await;
    assert_eq!(intent["device_id"], "remote");
    let events = ["intent-progress", "intent-end"];
    assert_eq!(rest(&mut client, id).await, events);
}

#[tokio::test]
async fn silence_is_no_recognised_text() {
    let ha = home().await;
    ha.set_voice(VoiceScript {
        heard: " ".into(),
        ..VoiceScript::default()
    });
    let mut client = Client::connect(&ha).await;
    let (id, _) = start(&mut client, run_to("tts")).await;
    send_audio(&mut client, &[1]).await;
    let failure = pipeline_event(&mut client, id, "error").await;
    let expected = json!({"code": "stt-no-text-recognized", "message": "No text recognized"});
    assert_eq!(failure, expected);
    pipeline_event(&mut client, id, "run-end").await;
}
