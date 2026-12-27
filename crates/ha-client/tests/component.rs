// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The states of Home Assistant, with and without its Unfolded Circle component.

mod common;

use common::{closed, config, end, next, ready};
use fake_ha::{Activity, Answer, End, FakeHa};
use ha_client::{EndReason, Event, Events, Key, ProtocolError};
use serde_json::{Value, json};

const INFO: &str = "unfoldedcircle/info";
const SUBSCRIBE: &str = "unfoldedcircle/event/entities/subscribe";
const CONFIGURE: &str = "unfoldedcircle/event/configure/subscribe";

fn new_state(event: &Event) -> &str {
    match event {
        Event::StateChanged { entity, .. } => &entity.state,
        other => panic!("no change: {other:?}"),
    }
}

/// Reads the states with this key, which have to be next.
async fn next_states(events: &mut Events, expected: Key) -> Vec<(String, String)> {
    match next(events).await {
        Event::States { key, states } => {
            assert_eq!(key, expected);
            let states = states.into_iter().map(|s| (s.entity_id, s.state));
            states.collect()
        }
        other => panic!("no states: {other:?}"),
    }
}

#[tokio::test]
async fn message_ids_increase_when_the_component_appears_on_an_open_connection() {
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(config(&ha)).await;
    ha.set_component(true);

    let key = client.new_key();
    client.get_states(key, Vec::new()).await.expect("sent");
    assert_eq!(next(&mut events).await, Event::ComponentFound);
    next_states(&mut events, key).await;
    ha.expect_message(SUBSCRIBE).await;

    assert_eq!(ha.messages(INFO).len(), 2);
    let record = ha.record();
    let messages = record.iter().filter_map(|entry| match &entry.activity {
        Activity::Message(message) => message["id"].as_u64(),
        _ => None,
    });
    let expected: Vec<u64> = (1..=9).collect();
    assert_eq!(messages.collect::<Vec<_>>(), expected);
}

#[tokio::test]
async fn component_messages_are_not_sent_without_the_component() {
    let ha = FakeHa::start().await;
    let (client, _events) = ready(config(&ha)).await;
    let entities = vec!["light.kitchen".to_owned(), "light.den".to_owned()];
    let set = client.set_subscribed_entities(entities.into()).await;
    set.expect("set");
    client.set_remote_name("remote-den").await.expect("set");
    client
        .call_service("light", "turn_on", "light.kitchen", None)
        .await
        .expect("sent");
    ha.expect_message("call_service").await;

    assert_eq!(ha.messages(SUBSCRIBE), Vec::<Value>::new());
    assert_eq!(ha.messages(CONFIGURE), Vec::<Value>::new());
    assert_eq!(ha.messages("subscribe_events").len(), 1);
}

#[tokio::test]
async fn a_connection_that_only_logs_in_sends_nothing_else() {
    let ha = FakeHa::builder().component().start().await;
    let config = ha_client::Config {
        login_only: true,
        ..config(&ha)
    };
    let (client, mut events) = ha_client::connect(config).expect("a connection");
    let first = next(&mut events).await;
    assert!(matches!(first, Event::Authenticated { .. }), "{first:?}");
    let more = tokio::time::timeout(std::time::Duration::from_millis(300), events.recv()).await;
    assert!(more.is_err(), "{more:?}");
    client.close();
    client.closed().await;
    let record = ha.record();
    let is_message = |entry: &fake_ha::Entry| matches!(entry.activity, Activity::Message(_));
    assert!(!record.iter().any(is_message), "{record:?}");
}

#[tokio::test]
async fn subscribed_entities_are_sent_to_the_component() {
    let ha = FakeHa::builder().component().start().await;
    let (client, _events) = ready(config(&ha)).await;
    let first = ha.expect_message(SUBSCRIBE).await;
    assert_eq!(first["data"]["entities"], json!(["light.kitchen"]));

    let entities = vec!["light.kitchen".to_owned(), "light.den".to_owned()];
    let set = client.set_subscribed_entities(entities.into()).await;
    set.expect("set");
    let second = ha.expect_message(SUBSCRIBE).await;
    let expected = json!({
        "entities": ["light.kitchen", "light.den"],
        "client_id": "remote-kitchen",
    });
    assert_eq!(second["data"], expected);
    let ended = ha
        .expect_message("unfoldedcircle/event/entities/unsubscribe")
        .await;
    assert_eq!(ended["data"]["subscription_id"], first["id"]);
    assert_eq!(ha.messages("subscribe_events"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_loaded_component_is_found_and_sends_the_changes() {
    let ha = FakeHa::start().await;
    let (_client, mut events) = ready(config(&ha)).await;
    ha.expect_message("subscribe_events").await;
    ha.set_component(true);
    ha.load_component("unfoldedcircle");
    assert_eq!(next(&mut events).await, Event::ComponentFound);

    ha.expect_message(SUBSCRIBE).await;
    ha.set_state("light.den", "on", json!({}));
    ha.set_state("light.kitchen", "on", json!({}));
    // Only the entities of the Remote are reported from now on.
    let Event::StateChanged { entity, .. } = next(&mut events).await else {
        panic!("no change");
    };
    assert_eq!(entity.entity_id, "light.kitchen");
}

#[tokio::test]
async fn the_choice_of_a_user_is_reported() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state("light.den", "off", json!({}));
    let (_client, mut events) = ready(config(&ha)).await;
    ha.expect_message(CONFIGURE).await;
    ha.choose_entities("remote-kitchen", &["light.den"]);
    match next(&mut events).await {
        Event::ComponentEntities(entities) => assert_eq!(entities[0].entity_id, "light.den"),
        other => panic!("no choice: {other:?}"),
    }
}

#[tokio::test]
async fn changes_before_and_after_the_states_are_read_in_that_order() {
    for component in [false, true] {
        let ha = FakeHa::start().await;
        ha.set_component(component);
        ha.set_state("light.kitchen", "0", json!({}));
        let (client, mut events) = ready(config(&ha)).await;
        if component {
            ha.expect_message(SUBSCRIBE).await;
        }
        let kind = if component {
            "unfoldedcircle/entities/states"
        } else {
            "get_states"
        };
        ha.hold(kind);
        let key = client.new_key();
        let entities = vec!["light.kitchen".to_owned()];
        client.get_states(key, entities).await.expect("sent");
        ha.expect_message(kind).await;

        ha.set_state("light.kitchen", "1", json!({}));
        ha.release(kind);
        ha.set_state("light.kitchen", "2", json!({}));

        assert_eq!(new_state(&next(&mut events).await), "1");
        let expected = [("light.kitchen".to_owned(), "1".to_owned())];
        assert_eq!(next_states(&mut events, key).await, expected);
        assert_eq!(new_state(&next(&mut events).await), "2");
    }
}

#[tokio::test]
async fn the_order_stays_when_the_owner_does_not_read() {
    // More than what fits into the channels of the client and of the transport.
    const CHANGES: usize = 300;
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "start", json!({}));
    let (client, mut events) = ready(config(&ha)).await;
    ha.hold("get_states");
    let key = client.new_key();
    client.get_states(key, Vec::new()).await.expect("sent");
    ha.expect_message("get_states").await;

    for change in 0..CHANGES {
        ha.set_state("light.kitchen", &change.to_string(), json!({}));
    }
    ha.release("get_states");
    for change in CHANGES..2 * CHANGES {
        ha.set_state("light.kitchen", &change.to_string(), json!({}));
    }
    // It is answered although no event is read.
    client
        .call_service("light", "turn_on", "light.kitchen", None)
        .await
        .expect("sent");
    ha.expect_message("call_service").await;

    for change in 0..CHANGES {
        assert_eq!(new_state(&next(&mut events).await), change.to_string());
    }
    let expected = [("light.kitchen".to_owned(), (CHANGES - 1).to_string())];
    assert_eq!(next_states(&mut events, key).await, expected);
    for change in CHANGES..2 * CHANGES {
        assert_eq!(new_state(&next(&mut events).await), change.to_string());
    }
}

#[tokio::test]
async fn a_refused_states_request_closes_the_connection() {
    let ha = FakeHa::start().await;
    ha.answer_once("get_states", Answer::error("unknown_error", "Failed"));
    let (client, mut events) = ready(config(&ha)).await;
    let key = client.new_key();
    client.get_states(key, Vec::new()).await.expect("sent");
    let reason = EndReason::Protocol(ProtocolError::StatesRefused);
    assert_eq!(end(&mut events).await, reason);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1007)));
    closed(&client).await;
}
