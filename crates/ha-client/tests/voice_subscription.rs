// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! A voice run of the simulated Home Assistant over a subscription and binary audio, with plain
//! JSON.

mod common;

use common::{LIMIT, config, next, ready};
use fake_ha::{Activity, FakeHa, Pipeline};
use ha_client::{Event, Events, Fields, HaClient, Key, RequestError, Update};
use serde_json::{Value, json};

const RUN: &str = "assist_pipeline/run";

/// The events of a run after its speech has ended, up to its end.
const ANSWER: [&str; 7] = [
    "stt-end",
    "intent-start",
    "intent-progress",
    "intent-end",
    "tts-start",
    "tts-end",
    "run-end",
];

async fn home() -> (FakeHa, HaClient, Events) {
    let ha = FakeHa::start().await;
    ha.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    let (client, events) = ready(config(&ha)).await;
    (ha, client, events)
}

/// Asks for a run of this pipeline.
async fn subscribe(client: &HaClient, pipeline: &str) -> Key {
    let request = json!({
        "start_stage": "stt",
        "end_stage": "tts",
        "input": {"sample_rate": 16000},
        "pipeline": pipeline,
    });
    let Value::Object(fields) = request else {
        unreachable!("an object");
    };
    let key = client.new_key();
    let sent = client.subscribe(key, RUN, fields, LIMIT).await;
    sent.expect("sent");
    key
}

/// What happens next, which has to be with this run.
async fn update(events: &mut Events, run: Key) -> Update {
    match next(events).await {
        Event::Subscription { key, what } => {
            assert_eq!(key, run);
            what
        }
        other => panic!("nothing of the run: {other:?}"),
    }
}

/// The content of the next event of the run, which has to be of this type.
async fn event(events: &mut Events, run: Key, kind: &str) -> Value {
    match update(events, run).await {
        Update::Event(mut event) => {
            assert_eq!(event["type"], kind);
            event["data"].take()
        }
        other => panic!("no {kind}: {other:?}"),
    }
}

/// Starts a run, and returns its key and the number for its audio.
async fn start(client: &HaClient, events: &mut Events) -> (Key, u8) {
    let run = subscribe(client, "p1").await;
    assert_eq!(update(events, run).await, Update::Started);
    let started = event(events, run, "run-start").await;
    let handler = started["runner_data"]["stt_binary_handler_id"].as_u64();
    let handler = u8::try_from(handler.expect("a number")).expect("a byte");
    event(events, run, "stt-start").await;
    (run, handler)
}

/// Sends audio, and waits until Home Assistant has it.
async fn send(ha: &FakeHa, client: &HaClient, handler: u8, audio: &[u8]) {
    client.send_audio(handler, audio).await.expect("sent");
    let expected = Activity::Binary {
        handler: Some(handler),
        size: audio.len(),
    };
    ha.expect("audio", |entry| entry.activity == expected).await;
}

/// The next event is a change of a state made now: nothing else was reported before it.
async fn assert_nothing_more(ha: &FakeHa, events: &mut Events) {
    ha.set_state("light.kitchen", "on", json!({}));
    let event = next(events).await;
    assert!(matches!(event, Event::StateChanged { .. }), "{event:?}");
}

#[tokio::test]
async fn audio_arrives_at_the_run_whose_number_it_has() {
    let (ha, client, mut events) = home().await;
    let (_first, first_handler) = start(&client, &mut events).await;
    let (second, handler) = start(&client, &mut events).await;
    assert_ne!(handler, first_handler);

    send(&ha, &client, handler, &[1, 2, 3, 4]).await;
    send(&ha, &client, handler, &[5, 6]).await;
    event(&mut events, second, "stt-vad-start").await;

    let runs = ha.runs();
    assert_eq!(runs[0].audio, Vec::<u8>::new());
    assert_eq!(runs[1].handler, handler);
    assert_eq!(runs[1].audio, [1, 2, 3, 4, 5, 6]);
}

#[tokio::test]
async fn the_client_can_end_the_audio() {
    let (ha, client, mut events) = home().await;
    let (run, handler) = start(&client, &mut events).await;
    send(&ha, &client, handler, &[1, 2, 3, 4]).await;
    event(&mut events, run, "stt-vad-start").await;

    send(&ha, &client, handler, &[]).await;
    // No `stt-vad-end`: Home Assistant did not hear the end of the speech.
    for kind in ANSWER {
        event(&mut events, run, kind).await;
    }
    assert_eq!(ha.runs()[0].audio, [1, 2, 3, 4]);
    assert!(ha.runs()[0].finished);
}

#[tokio::test]
async fn audio_is_still_sent_after_home_assistant_has_ended_the_speech() {
    let (ha, client, mut events) = home().await;
    let (run, handler) = start(&client, &mut events).await;
    send(&ha, &client, handler, &[1, 2, 3, 4]).await;
    event(&mut events, run, "stt-vad-start").await;

    ha.end_speech();
    // Before the owner knows of it, and after.
    send(&ha, &client, handler, &[5, 6]).await;
    event(&mut events, run, "stt-vad-end").await;
    send(&ha, &client, handler, &[7]).await;
    send(&ha, &client, handler, &[]).await;

    for kind in ANSWER {
        event(&mut events, run, kind).await;
    }
    assert_eq!(ha.runs()[0].audio, [1, 2, 3, 4]);
    assert_nothing_more(&ha, &mut events).await;
}

#[tokio::test]
async fn the_error_after_the_end_of_a_run_is_reported() {
    let (ha, client, mut events) = home().await;
    let (run, _) = start(&client, &mut events).await;
    ha.time_out_runs();
    event(&mut events, run, "run-end").await;
    let error = event(&mut events, run, "error").await;
    assert_eq!(error["code"], "timeout");
}

#[tokio::test]
async fn a_run_of_an_unknown_pipeline_is_refused() {
    let (ha, client, mut events) = home().await;
    let run = subscribe(&client, "p9").await;
    match update(&mut events, run).await {
        Update::Refused(RequestError::Failed { code, .. }) => {
            assert_eq!(code, "pipeline-not-found");
        }
        other => panic!("not refused: {other:?}"),
    }
    assert_nothing_more(&ha, &mut events).await;
}

#[tokio::test]
async fn unsubscribing_ends_an_open_run() {
    let (ha, client, mut events) = home().await;
    let (run, _) = start(&client, &mut events).await;
    client.unsubscribe(run, LIMIT).await.expect("unsubscribed");

    let request = ha.expect_message(RUN).await;
    let unsubscribe = ha.expect_message("unsubscribe_events").await;
    assert_eq!(unsubscribe["subscription"], request["id"]);
    assert!(ha.runs()[0].finished);
    // Home Assistant ends the run with `run-end`, which is not reported any more.
    assert_nothing_more(&ha, &mut events).await;
}

#[tokio::test]
async fn a_forgotten_run_goes_on_without_being_reported() {
    let (ha, client, mut events) = home().await;
    let (run, _) = start(&client, &mut events).await;
    client.forget(run).await.expect("forgotten");
    assert!(!ha.runs()[0].finished);

    // Sends `run-end` and `error`.
    ha.time_out_runs();
    assert_nothing_more(&ha, &mut events).await;
    // A message of the client would have arrived before this one is answered.
    let list = client.request("assist_pipeline/pipeline/list", Fields::new(), LIMIT);
    list.await.expect("answered");
    assert_eq!(ha.messages("unsubscribe_events"), Vec::<Value>::new());
}
