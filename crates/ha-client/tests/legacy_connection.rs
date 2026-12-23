// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The connection tests of the driver of today (`crates/legacy/tests/ha_connection.rs`), as far
//! as they are about one connection. Retrying, standby and what the Remote is told are tested with
//! the connection in the driver.
//!
//! | Test of today | Where |
//! |---|---|
//! | `connect_authenticates_and_reports_connected` | here: `ready_follows_the_confirmed_subscription` |
//! | `second_connect_request_does_not_open_a_second_connection` | with the connection in the driver |
//! | `lost_connection_is_reconnected_with_a_new_session` | here: `a_new_client_after_a_lost_connection_has_a_session_of_its_own`; the reconnect with the connection in the driver |
//! | `unreachable_server_is_retried_until_it_is_back` | `connection.rs`: `a_refused_connection_is_unreachable`; the retries with the connection in the driver |
//! | `reconnect_delay_above_its_maximum_still_connects` | with the connection in the driver |
//! | `reconnect_attempt_limit_ends_in_error_state` | with the connection in the driver, where the limit is dropped |
//! | `invalid_token_ends_in_error_state_without_reconnecting` | `connection.rs`: `a_rejected_token_is_sent_once_and_nothing_after_it`; no retry with the connection in the driver |
//! | `invalid_message_closes_the_session_and_reconnects` | `connection.rs`: `a_text_that_is_no_json_closes_with_1007`; the reconnect with the connection in the driver |
//! | `fragmented_message_within_the_size_limit_is_accepted` | here: `a_message_in_two_frames_within_the_size_limit_is_accepted` |
//! | `fragmented_message_above_the_size_limit_drops_the_connection` | `connection.rs`: `a_message_above_the_size_limit_ends_the_connection`; the reconnect with the connection in the driver |
//! | `disconnect_request_closes_the_connection_for_good` | `connection.rs`: `closing_a_connection_sends_what_was_requested_before_and_the_close_frame` |
//! | `disconnect_request_stops_a_running_reconnection` | `connection.rs`: `closing_ends_an_attempt`; the retries with the connection in the driver |
//! | `standby_disconnects_and_wakeup_reconnects` | with the connection in the driver |
//! | `api_heartbeat_pings_are_sent_and_keep_the_connection` | here: `answered_ping_messages_keep_the_connection` |
//! | `unanswered_api_heartbeat_reconnects` | here: `unanswered_ping_messages_end_the_connection`; the reconnect with the connection in the driver |
//! | `ping_frame_heartbeat_keeps_the_connection_without_api_pings` | here: `answered_ping_frames_keep_the_connection_without_ping_messages` |
//! | `message_ids_increase_when_the_component_appears_on_an_open_connection` | `component.rs`: the same name |
//! | `component_messages_are_not_sent_without_the_component` | `component.rs`: the same name |
//! | `subscribed_entities_are_sent_to_the_component` | `component.rs`: the same name |

mod common;

use common::{LIMIT, config, connect, end, ms, next, ready};
use fake_ha::{Activity, Answer, End, FakeHa};
use ha_client::{Config, EndReason, Event, Fields, Heartbeat, Update};
use serde_json::{Value, json};

/// A request Home Assistant answers.
const DISPLAY_LIST: &str = "config/entity_registry/list_for_display";

/// The timeout is far above the interval, so that a busy machine does not end the connection.
fn heartbeat(ping_frames: bool) -> Heartbeat {
    Heartbeat::new(ms(100), ms(500), ping_frames)
}

/// More pings than fit into the timeout: without answers the connection would have ended.
const PINGS: usize = 8;

// `connect_authenticates_and_reports_connected`
#[tokio::test]
async fn ready_follows_the_confirmed_subscription() {
    let ha = FakeHa::start().await;
    ha.hold("subscribe_events");
    let (client, mut events) = connect(config(&ha));
    let authenticated = next(&mut events).await;
    assert!(matches!(authenticated, Event::Authenticated { .. }));
    ha.expect_message("subscribe_events").await;

    // An answer that is an event: a `Ready` sent before it would be read first.
    let key = client.new_key();
    let sent = client.subscribe(key, "no/such/command", Fields::new(), LIMIT);
    sent.await.expect("sent");
    let event = next(&mut events).await;
    assert!(
        matches!(
            event,
            Event::Subscription {
                what: Update::Refused(_),
                ..
            }
        ),
        "{event:?}"
    );

    ha.release("subscribe_events");
    let ready = Event::Ready { component: false };
    assert_eq!(next(&mut events).await, ready);

    ha.expect_client().await;
    let subscriptions = ha.messages("subscribe_events");
    let state_changes = subscriptions
        .iter()
        .filter(|message| message["event_type"] == "state_changed");
    assert_eq!(state_changes.count(), 1);
}

// `lost_connection_is_reconnected_with_a_new_session`
#[tokio::test]
async fn a_new_client_after_a_lost_connection_has_a_session_of_its_own() {
    let ha = FakeHa::start().await;
    // The type and the identifier of the messages of a connection, up to its last one.
    let session = async |connection: usize| {
        ha.expect("the last message of a session", |entry| {
            let message = entry.message("subscribe_events");
            entry.connection == connection
                && message.is_some_and(|message| message["event_type"] == "component_loaded")
        })
        .await;
        let record = ha.record().into_iter();
        let messages = record.filter_map(|entry| match entry.activity {
            Activity::Message(message) if entry.connection == connection => {
                Some((message["type"].clone(), message["id"].clone()))
            }
            _ => None,
        });
        messages.collect::<Vec<(Value, Value)>>()
    };
    let expected = [
        (json!("unfoldedcircle/info"), json!(1)),
        (json!("subscribe_events"), json!(2)),
        (json!("subscribe_events"), json!(3)),
    ];

    let (_client, mut events) = ready(config(&ha)).await;
    assert_eq!(session(1).await, expected);
    ha.drop_connections();
    let reason = end(&mut events).await;
    assert!(matches!(reason, EndReason::Lost(_)), "{reason:?}");

    let (_client, _events) = ready(config(&ha)).await;
    assert_eq!(session(2).await, expected);
}

// `fragmented_message_within_the_size_limit_is_accepted`
#[tokio::test]
async fn a_message_in_two_frames_within_the_size_limit_is_accepted() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(Config {
        max_message_size: 1024,
        ..config(&ha)
    })
    .await;
    // Two frames of 500 bytes: a message of 1000 bytes, which the client has no use for.
    ha.send_in_two_frames(500);
    ha.set_state("light.kitchen", "on", json!({}));
    let event = next(&mut events).await;
    assert!(matches!(event, Event::StateChanged { .. }), "{event:?}");
}

// `api_heartbeat_pings_are_sent_and_keep_the_connection`
#[tokio::test]
async fn answered_ping_messages_keep_the_connection() {
    let ha = FakeHa::start().await;
    let (client, _events) = ready(Config {
        heartbeat: heartbeat(false),
        ..config(&ha)
    })
    .await;
    for _ in 0..PINGS {
        ha.expect_message("ping").await;
    }
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");
}

// `unanswered_api_heartbeat_reconnects`
#[tokio::test]
async fn unanswered_ping_messages_end_the_connection() {
    let ha = FakeHa::start().await;
    ha.answer_always("ping", Answer::Silence);
    let (_client, mut events) = ready(Config {
        heartbeat: heartbeat(false),
        ..config(&ha)
    })
    .await;
    // Home Assistant goes on sending changes all the time: only a `pong` counts.
    let changes = async {
        for change in 0_u64.. {
            ha.set_state("light.kitchen", &change.to_string(), json!({}));
            if let Event::Ended(reason) = next(&mut events).await {
                return reason;
            }
        }
        unreachable!("the changes do not run out");
    };
    let reason = tokio::time::timeout(LIMIT, changes).await;
    let reason = reason.expect("the connection ends in time");
    assert_eq!(reason, EndReason::HeartbeatTimeout);
    assert!(!ha.messages("ping").is_empty());
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
}

// `ping_frame_heartbeat_keeps_the_connection_without_api_pings`
#[tokio::test]
async fn answered_ping_frames_keep_the_connection_without_ping_messages() {
    let ha = FakeHa::start().await;
    let (client, _events) = ready(Config {
        heartbeat: heartbeat(true),
        ..config(&ha)
    })
    .await;
    for _ in 0..PINGS {
        ha.expect("a ping frame", |e| e.activity == Activity::PingFrame)
            .await;
    }
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(ha.messages("ping"), Vec::<Value>::new());
}
