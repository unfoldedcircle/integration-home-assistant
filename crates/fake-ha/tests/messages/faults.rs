// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What goes wrong because a test asks for it.

use std::time::Duration;

use fake_ha::{Activity, Answer, End, FakeHa};
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio_tungstenite::tungstenite::Message;

use crate::client::{Client, error, result_of, tcp};

#[tokio::test]
async fn a_refused_connection_gets_no_handshake() {
    let ha = FakeHa::start().await;
    ha.refuse_connections(true);
    let refused = tokio_tungstenite::client_async(ha.url(), tcp(&ha).await).await;
    assert!(refused.is_err());
    let refused = |entry: &fake_ha::Entry| entry.activity == Activity::Refused;
    assert_eq!(ha.expect("a refusal", refused).await.connection, 0);

    ha.refuse_connections(false);
    Client::connect(&ha).await;
}

#[tokio::test]
async fn a_dropped_connection_ends_without_a_close_frame() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.drop_connections();
    assert_eq!(client.next_frame().await, None);
    assert_eq!(ha.expect_end().await, End::Dropped);
}

#[tokio::test(start_paused = true)]
async fn a_client_that_does_not_read_can_be_dropped() {
    let ha = FakeHa::start().await;
    let (near, far) = tokio::io::duplex(1024);
    ha.serve(far);
    let mut client = Client::over(&ha.url(), near).await;
    client.authenticate().await;
    ha.send_text("x".repeat(5000));
    client.ask("ping", json!({})).await;
    ha.expect_message("ping").await;
    ha.drop_connections();
    assert_eq!(ha.expect_end().await, End::Dropped);
}

#[tokio::test]
async fn a_connection_is_closed_with_the_chosen_code() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.close_connections(1001);
    assert_eq!(client.closed_with().await, 1001);
    assert_eq!(ha.expect_end().await, End::ByServer(1001));
}

#[tokio::test]
async fn a_lost_client_is_noticed() {
    let ha = FakeHa::start().await;
    drop(Client::connect(&ha).await);
    assert_eq!(ha.expect_end().await, End::Lost);
}

#[tokio::test]
async fn a_silent_server_goes_on_where_it_stopped() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let id = client.ask("subscribe_events", json!({})).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));

    ha.go_silent(true);
    ha.set_state("light.kitchen", "on", json!({}));
    let ping = client.ask("ping", json!({})).await;
    let quiet = tokio::time::timeout(Duration::from_millis(100), client.next()).await;
    assert!(quiet.is_err(), "{quiet:?}");
    assert!(ha.messages("ping").is_empty());

    // A new connection gets no handshake.
    let url = ha.url();
    let handshake = tokio_tungstenite::client_async(&url, tcp(&ha).await);
    let handshake = tokio::time::timeout(Duration::from_millis(100), handshake).await;
    assert!(handshake.is_err());

    ha.go_silent(false);
    assert_eq!(client.event(id).await["event_type"], "state_changed");
    assert_eq!(client.next().await, json!({"id": ping, "type": "pong"}));

    // Neither does a close frame pass, and what came before it is not lost.
    ha.go_silent(true);
    ha.set_state("light.kitchen", "off", json!({}));
    ha.close_connections(1000);
    let quiet = tokio::time::timeout(Duration::from_millis(100), client.next_frame()).await;
    assert!(quiet.is_err(), "{quiet:?}");
    ha.go_silent(false);
    assert_eq!(client.event(id).await["event_type"], "state_changed");
    assert_eq!(client.closed_with().await, 1000);
}

#[tokio::test]
async fn a_changed_token_holds_for_the_next_connection() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.change_token("new");
    client.nothing_more().await;
    let mut late = Client::open(&ha).await;
    late.send(&json!({"type": "auth", "access_token": FakeHa::TOKEN}))
        .await;
    assert_eq!(late.next().await["type"], "auth_invalid");
}

#[tokio::test]
async fn an_answer_is_replaced_once_or_until_told_otherwise() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.answer_once("get_states", Answer::error("unknown_error", "Broken"));
    ha.answer_once("get_states", Answer::Result(json!({"not": "a list"})));
    let broken = client.refused("get_states", json!({})).await;
    assert_eq!(broken, error("unknown_error", "Broken"));
    let odd = client.request("get_states", json!({})).await;
    assert_eq!(odd, json!({"not": "a list"}));
    assert_eq!(client.request("get_states", json!({})).await, json!([]));

    ha.answer_always("get_states", Answer::Silence);
    client.ask("get_states", json!({})).await;
    client.ask("get_states", json!({})).await;
    client.nothing_more().await;
    ha.answer_always("get_states", Answer::Result(json!(1)));
    ha.answer_once("get_states", Answer::Result(json!(2)));
    for expected in [2, 1, 1] {
        assert_eq!(client.request("get_states", json!({})).await, expected);
    }
    ha.answer_normally("get_states");
    assert_eq!(client.request("get_states", json!({})).await, json!([]));
}

#[tokio::test]
async fn an_answer_can_be_set_for_an_unknown_message() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.answer_once("config/get", Answer::Result(json!({"state": "RUNNING"})));
    let answer = client.request("config/get", json!({})).await;
    assert_eq!(answer, json!({"state": "RUNNING"}));
    let (code, _) = client.refused("config/get", json!({})).await;
    assert_eq!(code, "unknown_command");
}

#[tokio::test]
async fn a_held_answer_comes_after_later_ones_and_has_the_state_of_then() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    ha.hold("get_states");
    let held = client.ask("get_states", json!({})).await;
    client.nothing_more().await;

    ha.set_state("light.kitchen", "on", json!({}));
    ha.release("get_states");
    let answer = client.next().await;
    assert_eq!(answer["id"], held);
    assert_eq!(answer["result"][0]["entity_id"], "light.kitchen");
    let states = client.request("get_states", json!({})).await;
    assert_eq!(states.as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn unexpected_messages_reach_only_authenticated_clients() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let mut stranger = Client::open(&ha).await;

    ha.send_text("no JSON");
    assert_eq!(client.next_frame().await, Some(Message::text("no JSON")));
    ha.send_binary(&[1, 2]);
    assert_eq!(client.next_frame().await, Some(Message::binary(vec![1, 2])));
    let unknown = json!({"id": 77, "type": "result", "success": true, "result": null});
    ha.send(&unknown);
    assert_eq!(client.next().await, unknown);
    ha.send_in_two_frames(5000);
    let long = client.next_frame().await.expect("a message");
    assert_eq!(long.len(), 10_000);
    let long: Value = serde_json::from_str(long.to_text().expect("a text")).expect("JSON");
    assert_eq!(long["type"], "event");

    stranger.authenticate().await;

    // The same on the wire: a text frame that is not the last one, and its continuation.
    ha.send_in_two_frames(200);
    let mut frames = [0; 2 * (4 + 200)];
    let stream = client.socket.get_mut();
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut frames));
    read.await.expect("two frames in time").expect("two frames");
    let (first, second) = frames.split_at(4 + 200);
    assert_eq!(first[..4], [0x01, 126, 0, 200]);
    assert_eq!(second[..4], [0x80, 126, 0, 200]);
}
