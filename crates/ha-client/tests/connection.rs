// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! One connection to the simulated Home Assistant: what the handle and the events promise, and each
//! way it can end.

mod common;

use std::io;
use std::net::SocketAddr;
use std::sync::Once;

use common::{LIMIT, closed, config, connect, end, ms, next, ready};
use fake_ha::{Activity, Answer, End, FakeHa};
use ha_client::{
    AccessToken, Config, ConnectError, EndReason, Event, Fields, Heartbeat, Loss, ProtocolError,
    RequestError, Update,
};
use serde_json::{Value, json};
use tokio::net::TcpSocket;
use tokio::runtime::Handle;

/// A request Home Assistant answers.
const DISPLAY_LIST: &str = "config/entity_registry/list_for_display";

/// More events than the client and its transport keep for an owner that does not read.
const MANY: usize = 300;

/// A heartbeat that notices a silent server within half a second.
fn fast() -> Heartbeat {
    Heartbeat::new(ms(100), ms(300), false)
}

fn change_states(ha: &FakeHa) {
    for change in 0..MANY {
        ha.set_state("light.kitchen", &change.to_string(), json!({}));
    }
}

// Requests

#[tokio::test]
async fn a_connection_becomes_ready() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = connect(config(&ha));
    let ha_version = "2026.12.3".to_owned();
    assert_eq!(next(&mut events).await, Event::Authenticated { ha_version });
    let ready = Event::Ready { component: false };
    assert_eq!(next(&mut events).await, ready);
}

#[tokio::test]
async fn a_request_can_be_made_directly_after_the_authentication_and_not_before() {
    let ha = FakeHa::start().await;
    ha.go_silent(true);
    let (client, mut events) = connect(config(&ha));
    let early = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert_eq!(early, Err(RequestError::NotReady));

    ha.go_silent(false);
    let authenticated = next(&mut events).await;
    assert!(matches!(authenticated, Event::Authenticated { .. }));
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");
    // The request for the component has the first identifier.
    assert_eq!(ha.messages(DISPLAY_LIST).len(), 1);
    assert_eq!(ha.messages("unfoldedcircle/info")[0]["id"], 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_of_many_tasks_have_rising_identifiers() {
    const TASKS: usize = 20;
    let ha = FakeHa::start().await;
    let (client, _events) = ready(config(&ha)).await;
    let mut tasks = Vec::new();
    for _ in 0..TASKS {
        let client = client.clone();
        tasks.push(tokio::spawn(async move {
            client.request(DISPLAY_LIST, Fields::new(), LIMIT).await
        }));
    }
    for task in tasks {
        // One with an identifier that has not risen would be refused.
        let result = task.await.expect("no panic");
        assert!(result.is_ok(), "{result:?}");
    }
    let sent = ha.messages(DISPLAY_LIST);
    assert_eq!(sent.len(), TASKS);
    assert!(sent.is_sorted_by_key(|message| message["id"].as_u64()));
}

#[tokio::test]
async fn a_request_that_is_not_answered_times_out_and_the_connection_stays() {
    let ha = FakeHa::start().await;
    ha.answer_once(DISPLAY_LIST, Answer::Silence);
    let (client, _events) = ready(config(&ha)).await;
    let request = client.request(DISPLAY_LIST, Fields::new(), ms(50));
    // Long before something else wakes the client up.
    let result = tokio::time::timeout(ms(2000), request).await;
    assert_eq!(result.expect("in time"), Err(RequestError::Timeout));
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn a_waiting_request_ends_with_the_connection() {
    let ha = FakeHa::start().await;
    ha.hold(DISPLAY_LIST);
    let (client, mut events) = ready(config(&ha)).await;
    let drop_connection = async {
        ha.expect_message(DISPLAY_LIST).await;
        ha.drop_connections();
    };
    let request = client.request(DISPLAY_LIST, Fields::new(), LIMIT);
    let (result, ()) = tokio::join!(request, drop_connection);
    assert_eq!(result, Err(RequestError::ConnectionEnded));
    assert!(matches!(end(&mut events).await, EndReason::Lost(_)));
    closed(&client).await;
    let late = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert_eq!(late, Err(RequestError::ConnectionEnded));
}

#[tokio::test]
async fn a_subscription_that_is_refused_is_an_event() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    let key = client.new_key();
    let sent = client.subscribe(key, "no/such/command", Fields::new(), LIMIT);
    sent.await.expect("sent");
    let Event::Subscription { key: of, what } = next(&mut events).await else {
        panic!("no answer");
    };
    assert_eq!(of, key);
    assert!(
        matches!(&what, Update::Refused(RequestError::Failed { code, .. }) if code == "unknown_command"),
        "{what:?}"
    );
}

#[tokio::test]
async fn audio_is_a_binary_message() {
    let ha = FakeHa::start().await;
    let (client, _events) = ready(config(&ha)).await;
    client.send_audio(3, &[1, 2, 3, 4]).await.expect("sent");
    let expected = Activity::Binary {
        handler: Some(3),
        size: 4,
    };
    ha.expect("audio", |entry| entry.activity == expected).await;
}

// An owner or a server that is slow

#[tokio::test]
async fn a_full_event_channel_loses_nothing() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    change_states(&ha);
    // The client still sends while its events are not read.
    let call = client.call_service("light", "turn_on", "light.kitchen", None);
    call.await.expect("sent");
    ha.expect_message("call_service").await;
    for change in 0..MANY {
        match next(&mut events).await {
            Event::StateChanged { entity, .. } => assert_eq!(entity.state, change.to_string()),
            other => panic!("no change: {other:?}"),
        }
    }
}

#[tokio::test]
async fn a_request_of_the_code_that_should_read_the_events_ends_with_its_limit() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    change_states(&ha);
    let result = client.request(DISPLAY_LIST, Fields::new(), ms(200)).await;
    assert_eq!(result, Err(RequestError::Timeout));
    // The connection is as good as before.
    for _ in 0..MANY {
        let event = next(&mut events).await;
        assert!(matches!(event, Event::StateChanged { .. }));
    }
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn a_dead_connection_is_noticed_by_a_call_when_the_owner_does_not_read() {
    for heartbeat in [Heartbeat::Off, Heartbeat::new(ms(100), ms(300), true)] {
        let ha = FakeHa::start().await;
        let (client, mut events) = ready(Config {
            heartbeat,
            ..config(&ha)
        })
        .await;
        change_states(&ha);
        // The channel is full once a request gets no answer any more.
        let result = client.request(DISPLAY_LIST, Fields::new(), ms(200)).await;
        assert_eq!(result, Err(RequestError::Timeout));
        ha.drop_connections();
        ha.expect_end().await;

        // The first ones may still find a place in the network.
        let calls = async {
            loop {
                let call = client.call_service("light", "turn_on", "light.kitchen", None);
                if let Err(error) = call.await {
                    return error;
                }
                tokio::time::sleep(ms(5)).await;
            }
        };
        let error = tokio::time::timeout(LIMIT, calls).await;
        assert_eq!(error, Ok(RequestError::ConnectionEnded), "{heartbeat:?}");
        closed(&client).await;
        assert!(matches!(end(&mut events).await, EndReason::Lost(_)));
    }
}

#[tokio::test]
async fn what_ends_while_nobody_reads_is_reported_in_its_order_and_has_a_bound() {
    const SUBSCRIPTIONS: usize = 16;
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    change_states(&ha);
    let result = client.request(DISPLAY_LIST, Fields::new(), ms(200)).await;
    assert_eq!(result, Err(RequestError::Timeout));

    let mut keys = Vec::new();
    for _ in 0..SUBSCRIPTIONS {
        let key = client.new_key();
        let sent = client.subscribe(key, DISPLAY_LIST, Fields::new(), ms(20));
        sent.await.expect("sent");
        keys.push(key);
    }
    // All of them have timed out.
    tokio::time::sleep(ms(200)).await;
    let refused = client.subscribe(client.new_key(), DISPLAY_LIST, Fields::new(), LIMIT);
    assert_eq!(refused.await, Err(RequestError::Busy));
    let refused = client.get_states(client.new_key(), Vec::new()).await;
    assert_eq!(refused, Err(RequestError::Busy));

    // Not before the changes that arrived first.
    let mut changes = 0;
    let mut timed_out = Vec::new();
    while timed_out.len() < SUBSCRIPTIONS {
        match next(&mut events).await {
            Event::StateChanged { entity, .. } => {
                assert_eq!(entity.state, changes.to_string());
                changes += 1;
            }
            Event::Subscription { key, what } => {
                assert!(changes > 64, "after {changes} changes");
                assert_eq!(what, Update::Refused(RequestError::Timeout));
                timed_out.push(key);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(timed_out, keys);
}

#[tokio::test]
async fn an_event_does_not_overtake_the_ones_that_wait() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    change_states(&ha);
    let result = client.request(DISPLAY_LIST, Fields::new(), ms(200)).await;
    assert_eq!(result, Err(RequestError::Timeout));

    let replaced = client.new_key();
    let sent = client.get_states(replaced, Vec::new()).await;
    sent.expect("sent");
    // One place is free now, and the next event comes from the owner before the place is taken.
    assert!(matches!(
        next(&mut events).await,
        Event::StateChanged { .. }
    ));
    let sent = client.get_states(client.new_key(), Vec::new()).await;
    sent.expect("sent");

    let mut changes = 1;
    loop {
        match next(&mut events).await {
            Event::StateChanged { .. } => changes += 1,
            Event::StatesReplaced { key } => {
                assert_eq!(key, replaced);
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(changes > 64, "after {changes} changes");
}

// Closing

#[tokio::test]
async fn closing_ends_an_attempt() {
    let ha = FakeHa::start().await;
    ha.go_silent(true);
    let (client, mut events) = connect(config(&ha));
    client.close();
    assert_eq!(end(&mut events).await, EndReason::Closed);
    closed(&client).await;
}

#[tokio::test]
async fn closing_a_connection_sends_what_was_requested_before_and_the_close_frame() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    let call = || client.call_service("light", "turn_off", "light.kitchen", None);
    // Everything is asked for before the client gets to do something.
    let (first, second, ()) = tokio::join!(call(), call(), async { client.close() });
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(end(&mut events).await, EndReason::Closed);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
    assert_eq!(ha.messages("call_service").len(), 2);
}

#[tokio::test]
async fn closing_after_the_end_changes_nothing() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    ha.close_connections(1001);
    closed(&client).await;
    client.close();
    closed(&client).await;
    assert!(matches!(end(&mut events).await, EndReason::Lost(_)));
}

#[tokio::test]
async fn the_end_is_reported_after_the_events_that_were_not_read() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    change_states(&ha);
    let call = client.call_service("light", "turn_on", "light.kitchen", None);
    call.await.expect("sent");
    ha.expect_message("call_service").await;
    client.close();
    closed(&client).await;
    let first = next(&mut events).await;
    assert!(matches!(first, Event::StateChanged { .. }), "{first:?}");
    assert_eq!(end(&mut events).await, EndReason::Closed);
}

#[tokio::test]
async fn dropping_the_events_closes_the_connection() {
    let ha = FakeHa::start().await;
    let (client, events) = ready(config(&ha)).await;
    drop(events);
    closed(&client).await;
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
}

#[tokio::test]
async fn no_task_is_left_after_the_last_handle_is_dropped() {
    let ha = FakeHa::start().await;
    let tasks = Handle::current().metrics().num_alive_tasks();
    let (client, mut events) = ready(config(&ha)).await;
    let other = client.clone();
    drop(client);
    let call = other.call_service("light", "turn_on", "light.kitchen", None);
    call.await.expect("one handle is left");
    drop(other);
    assert_eq!(end(&mut events).await, EndReason::Closed);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));

    let gone = async {
        while Handle::current().metrics().num_alive_tasks() > tasks {
            tokio::time::sleep(ms(5)).await;
        }
    };
    let gone = tokio::time::timeout(LIMIT, gone).await;
    gone.expect("the tasks of the connection end");
}

// Failures

#[tokio::test]
async fn a_refused_connection_is_unreachable() {
    let ha = FakeHa::start().await;
    // Taken, so that no other test gets it, but nobody listens.
    let taken = TcpSocket::new_v4().expect("a socket");
    let any = SocketAddr::from(([127, 0, 0, 1], 0));
    taken.bind(any).expect("a port");
    let address = taken.local_addr().expect("an address");
    let (client, mut events) = connect(Config {
        url: format!("ws://{address}/api/websocket"),
        ..config(&ha)
    });
    match end(&mut events).await {
        EndReason::Unreachable(ConnectError::Io { kind, .. }) => {
            assert_eq!(kind, io::ErrorKind::ConnectionRefused);
        }
        other => panic!("{other:?}"),
    }
    closed(&client).await;
}

#[tokio::test]
async fn a_wrong_path_is_unreachable_with_the_status() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = connect(Config {
        url: ha.url().replace("/api/websocket", "/elsewhere"),
        ..config(&ha)
    });
    let reason = EndReason::Unreachable(ConnectError::Http(404));
    assert_eq!(end(&mut events).await, reason);
    assert_eq!(ha.record(), []);
}

#[tokio::test]
async fn a_server_that_does_not_answer_the_handshake_is_unreachable() {
    let ha = FakeHa::start().await;
    ha.go_silent(true);
    let (_client, mut events) = connect(Config {
        connect_timeout: ms(100),
        ..config(&ha)
    });
    let reason = EndReason::Unreachable(ConnectError::Timeout);
    assert_eq!(end(&mut events).await, reason);
}

#[tokio::test]
async fn an_address_that_is_none_fails_without_an_attempt() {
    let ha = FakeHa::start().await;
    for url in ["", "http://127.0.0.1:1/", "ws://", "home assistant"] {
        let result = ha_client::connect(Config {
            url: url.to_owned(),
            ..config(&ha)
        });
        assert!(result.is_err(), "{url}");
    }
}

#[tokio::test]
async fn a_server_that_goes_silent_after_the_opening_is_noticed() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = connect(Config {
        heartbeat: fast(),
        ..config(&ha)
    });
    ha.expect("a connection", |entry| entry.activity == Activity::Opened)
        .await;
    ha.go_silent(true);
    assert_eq!(end(&mut events).await, EndReason::HeartbeatTimeout);
    ha.go_silent(false);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
}

#[tokio::test]
async fn a_silent_server_is_noticed_with_ping_frames() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(Config {
        heartbeat: Heartbeat::new(ms(100), ms(300), true),
        ..config(&ha)
    })
    .await;
    ha.expect("a ping frame", |e| e.activity == Activity::PingFrame)
        .await;
    ha.go_silent(true);
    assert_eq!(end(&mut events).await, EndReason::HeartbeatTimeout);
    assert_eq!(ha.messages("ping"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_rejected_token_is_sent_once_and_nothing_after_it() {
    let ha = FakeHa::start().await;
    let (client, mut events) = connect(Config {
        token: AccessToken::new("wrong"),
        ..config(&ha)
    });
    let reason = end(&mut events).await;
    assert_eq!(reason, EndReason::Unauthorized);
    assert!(!reason.may_retry());
    // Both sides close: which one is first is a matter of time.
    let end = ha.expect_end().await;
    let closed_normally = [End::ByClient(Some(1000)), End::ByServer(1000)];
    assert!(closed_normally.contains(&end), "{end:?}");
    let expected = [Activity::Opened, Activity::Rejected, Activity::Ended(end)];
    let record = ha.record().into_iter().map(|entry| entry.activity);
    assert_eq!(record.collect::<Vec<_>>(), expected);
    closed(&client).await;
}

#[tokio::test]
async fn a_changed_token_counts_for_the_next_client() {
    let ha = FakeHa::start().await;
    let (_client, _events) = ready(config(&ha)).await;
    ha.change_token("new-token");
    let (_old, mut events) = connect(config(&ha));
    assert_eq!(end(&mut events).await, EndReason::Unauthorized);
    ready(Config {
        token: AccessToken::new("new-token"),
        ..config(&ha)
    })
    .await;
}

#[tokio::test]
async fn a_close_of_the_server_is_reported_with_its_code() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(config(&ha)).await;
    ha.close_connections(1001);
    let reason = end(&mut events).await;
    assert!(
        matches!(
            &reason,
            EndReason::Lost(Loss::ByServer {
                code: Some(1001),
                ..
            })
        ),
        "{reason:?}"
    );
    assert_eq!(ha.expect_end().await, End::ByServer(1001));
}

#[tokio::test]
async fn a_dropped_connection_is_lost() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(config(&ha)).await;
    ha.drop_connections();
    let reason = end(&mut events).await;
    assert!(matches!(reason, EndReason::Lost(_)), "{reason:?}");
    assert!(reason.may_retry());
}

#[tokio::test]
async fn a_text_that_is_no_json_closes_with_1007() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(config(&ha)).await;
    ha.send_text("no json");
    let reason = EndReason::Protocol(ProtocolError::NotJson);
    assert_eq!(end(&mut events).await, reason);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1007)));
}

#[tokio::test]
async fn a_binary_message_closes_with_1003() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(config(&ha)).await;
    ha.send_binary(&[1, 2]);
    let reason = EndReason::Protocol(ProtocolError::Binary);
    assert_eq!(end(&mut events).await, reason);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1003)));
}

#[tokio::test]
async fn a_message_above_the_size_limit_ends_the_connection() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(Config {
        max_message_size: 1024,
        ..config(&ha)
    })
    .await;
    ha.send_in_two_frames(700);
    let reason = end(&mut events).await;
    assert!(
        matches!(reason, EndReason::Lost(Loss::Failed(_))),
        "{reason:?}"
    );
    ha.expect_end().await;
}

// TLS

/// The client takes the crypto provider of the process.
fn install_crypto_provider() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        provider.install_default().expect("the first one");
    });
}

#[tokio::test]
async fn a_self_signed_certificate_is_not_accepted() {
    install_crypto_provider();
    let ha = FakeHa::builder().tls().start().await;
    let (_client, mut events) = connect(config(&ha));
    let reason = end(&mut events).await;
    assert!(
        matches!(reason, EndReason::Unreachable(ConnectError::Tls(_))),
        "{reason:?}"
    );
    assert_eq!(ha.record(), []);
}

#[tokio::test]
async fn a_self_signed_certificate_is_accepted_if_the_owner_says_so() {
    install_crypto_provider();
    let ha = FakeHa::builder().tls().start().await;
    let (_client, _events) = ready(Config {
        accept_invalid_certs: true,
        ..config(&ha)
    })
    .await;
    ha.expect_client().await;
}
