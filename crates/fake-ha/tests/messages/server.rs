// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The connection, the authentication, the rules of every message, and the record.

use std::time::Duration;

use fake_ha::{Activity, End, FakeHa};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::{Error, Message};

use crate::client::{Client, error_of, tcp};

#[tokio::test]
async fn a_wrong_token_is_rejected_and_the_connection_closed() {
    let ha = FakeHa::builder().token("right").start().await;
    for (message, reason) in [
        (
            json!({"type": "auth", "access_token": "wrong"}),
            "Invalid access token or password",
        ),
        (json!({"type": "auth"}), "Invalid access token or password"),
        (
            json!({"id": 1, "type": "get_states"}),
            "Auth message incorrectly formatted: ",
        ),
        // The right token, but no other message before the authentication has an identifier.
        (
            json!({"id": 1, "type": "auth", "access_token": "right"}),
            "Auth message incorrectly formatted: ",
        ),
    ] {
        let mut client = Client::open(&ha).await;
        client.send(&message).await;
        let answer = client.next().await;
        let text = answer["message"].as_str().expect("a text");
        // The end of the text names the problem.
        let complete = reason.ends_with(": ") || text == reason;
        assert!(text.starts_with(reason) && complete, "{text}");
        assert_eq!(answer, json!({"type": "auth_invalid", "message": text}));
        assert_eq!(client.closed_with().await, 1000);
        assert_eq!(ha.expect_end().await, End::ByServer(1000));
    }
}

#[tokio::test]
async fn another_path_is_not_found() {
    let ha = FakeHa::start().await;
    let url = ha.url().replace("/api/websocket", "/");
    let refused = tokio_tungstenite::client_async(&url, tcp(&ha).await).await;
    match refused {
        Err(Error::Http(response)) => assert_eq!(response.status(), 404),
        other => panic!("{other:?} is no answer 404"),
    }
}

#[tokio::test]
async fn an_identifier_has_to_increase() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let reused = "Identifier values have to increase.";

    client.send(&json!({"id": 5, "type": "ping"})).await;
    assert_eq!(client.next().await, json!({"id": 5, "type": "pong"}));
    for id in [5, 4] {
        client.send(&json!({"id": id, "type": "ping"})).await;
        let refused = error_of(&id.into(), "id_reuse", reused);
        assert_eq!(client.next().await, refused);
    }
}

#[tokio::test]
async fn an_unknown_message_does_not_use_up_its_identifier() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;

    client.send(&json!({"id": 1, "type": "nonsense"})).await;
    let unknown = error_of(&1.into(), "unknown_command", "Unknown command.");
    assert_eq!(client.next().await, unknown);
    client.send(&json!({"id": 1, "type": "ping"})).await;
    assert_eq!(client.next().await, json!({"id": 1, "type": "pong"}));
}

#[tokio::test]
async fn a_message_needs_an_identifier_and_a_type() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let incomplete = "Message incorrectly formatted.";

    for message in [
        json!({"type": "ping"}),
        json!({"id": 1}),
        json!({"id": "1", "type": "ping"}),
        json!({"id": 0, "type": "ping"}),
        json!({"id": 1, "type": 7}),
    ] {
        client.send(&message).await;
        let refused = error_of(&message["id"], "invalid_format", incomplete);
        assert_eq!(client.next().await, refused, "{message}");
    }
    client.send(&json!("text")).await;
    let refused = error_of(&0.into(), "invalid_format", incomplete);
    assert_eq!(client.next().await, refused);
}

#[tokio::test]
async fn an_unknown_member_is_refused_and_uses_up_the_identifier() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;

    let (code, text) = client.refused("get_states", json!({"extra": 1})).await;
    assert_eq!(code, "invalid_format");
    assert!(text.contains("extra"), "{text}");
    client.send(&json!({"id": 1, "type": "ping"})).await;
    assert_eq!(client.next().await["error"]["code"], "id_reuse");
    let (code, _) = client.refused("ping", json!({"extra": 1})).await;
    assert_eq!(code, "invalid_format");
}

#[tokio::test]
async fn a_list_holds_several_messages() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    client
        .send(&json!([{"id": 1, "type": "ping"}, {"id": 2, "type": "ping"}]))
        .await;
    assert_eq!(client.next().await["id"], 1);
    assert_eq!(client.next().await["id"], 2);
}

#[tokio::test]
async fn an_unreadable_message_ends_the_connection() {
    let ha = FakeHa::start().await;
    for message in [Message::text("{"), Message::binary(Vec::new())] {
        let mut client = Client::connect(&ha).await;
        client.send_frame(message).await;
        assert_eq!(client.closed_with().await, 1000);
    }
    for message in [Message::text("{"), Message::binary(vec![1, 2])] {
        let mut stranger = Client::open(&ha).await;
        stranger.send_frame(message).await;
        assert_eq!(stranger.closed_with().await, 1000);
    }
}

#[tokio::test]
async fn the_record_has_the_order_over_two_connections_and_no_token() {
    let ha = FakeHa::start().await;
    let mut first = Client::connect(&ha).await;
    let mut second = Client::connect(&ha).await;
    let states = second.request("get_states", json!({})).await;
    assert_eq!(states, json!([]));
    first.nothing_more().await;
    // A client that sends the authentication twice.
    let again = json!({"id": 9, "type": "auth", "access_token": FakeHa::TOKEN});
    first.send(&again).await;
    assert_eq!(first.next().await["error"]["code"], "unknown_command");
    first.socket.close(None).await.expect("a close frame");

    assert_eq!(ha.expect_client().await, 1);
    assert_eq!(ha.expect_client().await, 2);
    assert_eq!(ha.expect_end().await, End::ByClient(None));
    let record: Vec<(usize, Activity)> = ha
        .record()
        .into_iter()
        .map(|entry| (entry.connection, entry.activity))
        .collect();
    let message = |message: Value| Activity::Message(message);
    assert_eq!(
        record,
        [
            (1, Activity::Opened),
            (1, Activity::Authenticated),
            (2, Activity::Opened),
            (2, Activity::Authenticated),
            (2, message(json!({"id": 1, "type": "get_states"}))),
            (1, message(json!({"id": 1, "type": "ping"}))),
            (
                1,
                message(json!({"id": 9, "type": "auth", "access_token": "**redacted**"}))
            ),
            (1, Activity::Ended(End::ByClient(None))),
        ]
    );
    assert!(!format!("{:?}", ha.record()).contains(FakeHa::TOKEN));
}

#[tokio::test]
async fn an_entry_is_returned_once() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    client.nothing_more().await;
    client.nothing_more().await;
    assert_eq!(ha.expect_message("ping").await["id"], 1);
    assert_eq!(ha.expect_message("ping").await["id"], 2);
    client.nothing_more().await;
    ha.skip_record();
    client.nothing_more().await;
    assert_eq!(ha.expect_message("ping").await["id"], 4);
    assert_eq!(ha.messages("ping").len(), 4);
}

#[tokio::test(start_paused = true)]
#[should_panic(
    expected = "Home Assistant did not get: call_service. It got:\nEntry { connection: 1, \
                           activity: Opened }"
)]
async fn a_failed_expectation_lists_what_came_instead() {
    let ha = FakeHa::start().await;
    let (near, far) = tokio::io::duplex(4096);
    ha.serve(far);
    let _client = Client::over(&ha.url(), near).await;
    ha.expect_message("call_service").await;
}

#[tokio::test(start_paused = true)]
async fn over_a_stream_in_memory_the_timers_of_the_client_stand_still() {
    let ha = FakeHa::start().await;
    let (near, far) = tokio::io::duplex(4096);
    ha.serve(far);
    let started = tokio::time::Instant::now();
    let session = async {
        let mut client = Client::over(&ha.url(), near).await;
        client.authenticate().await;
        client.request("get_states", json!({})).await
    };
    let states = tokio::time::timeout(Duration::from_millis(1), session).await;
    assert_eq!(states.expect("no time passes"), json!([]));
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn it_reads_while_the_client_does_not() {
    let ha = FakeHa::start().await;
    ha.set_state("sensor.long", "1", json!({"text": "x".repeat(20_000)}));
    let (near, far) = tokio::io::duplex(4096);
    ha.serve(far);
    let mut client = Client::over(&ha.url(), near).await;
    client.authenticate().await;
    let states = client.ask("get_states", json!({})).await;
    let long = json!({"extra": "x".repeat(20_000)});
    let sent = tokio::time::timeout(Duration::from_secs(1), client.ask("ping", long)).await;
    assert!(sent.is_ok(), "both sides wait for each other");
    assert_eq!(client.next().await["id"], states);
    assert_eq!(client.next().await["error"]["code"], "invalid_format");
}

#[tokio::test]
async fn an_expectation_may_use_the_server() {
    let ha = FakeHa::start().await;
    let _client = Client::connect(&ha).await;
    let opened = ha.expect("a connection", |_| ha.record().len() == 2).await;
    assert_eq!(opened.activity, Activity::Opened);
}

#[tokio::test]
async fn dropping_it_ends_the_connections_and_the_server() {
    let ha = FakeHa::start().await;
    let url = ha.url();
    let mut client = Client::connect(&ha).await;
    drop(ha);
    assert_eq!(client.next_frame().await, None);
    let address = url.trim_start_matches("ws://").split('/').next();
    let again = tokio::net::TcpStream::connect(address.expect("an address")).await;
    assert!(again.is_err());
}

#[tokio::test]
async fn a_version_can_be_chosen() {
    let ha = FakeHa::builder().version("2024.1.0").start().await;
    let (mut socket, _) = tokio_tungstenite::client_async(ha.url(), tcp(&ha).await)
        .await
        .expect("a WebSocket handshake");
    let hello = futures_util::StreamExt::next(&mut socket).await;
    let hello = hello.expect("a message").expect("a message");
    assert!(hello.to_string().contains("2024.1.0"));
}
