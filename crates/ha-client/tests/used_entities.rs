// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities the Remotes use on a Home Assistant without its Unfolded Circle component: the
//! client follows them itself.

mod common;

use common::{closed, config, connect, end, next, ready};
use fake_ha::{Answer, End, FakeHa};
use ha_client::{
    Config, EndReason, EntityState, Event, Events, ProtocolError, Revision, UsedEntities,
};
use serde_json::{Value, json};

const SUBSCRIBE: &str = "subscribe_entities";
const UNSUBSCRIBE: &str = "unsubscribe_events";

fn only(entities: &[&str]) -> UsedEntities {
    let entities = entities.iter().map(|&id| id.to_owned());
    entities.collect::<Vec<_>>().into()
}

fn all() -> UsedEntities {
    UsedEntities {
        all: true,
        ..UsedEntities::default()
    }
}

fn using(ha: &FakeHa, used: UsedEntities) -> Config {
    Config {
        subscribed_entities: used,
        ..config(ha)
    }
}

/// What the tests look at of [`Event::FirstStates`].
#[derive(Debug, PartialEq)]
struct First {
    states: Vec<(String, String)>,
    missing: Vec<String>,
    whole: bool,
}

fn first(states: &[(&str, &str)], missing: &[&str], whole: bool) -> First {
    let states = states.iter().map(|&(id, s)| (id.to_owned(), s.to_owned()));
    First {
        states: states.collect(),
        missing: missing.iter().map(|&id| id.to_owned()).collect(),
        whole,
    }
}

/// Reads the first states, which have to be next.
async fn next_first(events: &mut Events) -> (Revision, First) {
    match next(events).await {
        Event::FirstStates {
            revision,
            states,
            missing,
            whole,
        } => {
            let states = states.into_iter().map(|s| (s.entity_id, s.state));
            let first = First {
                states: states.collect(),
                missing,
                whole,
            };
            (revision, first)
        }
        other => panic!("no first states: {other:?}"),
    }
}

/// Reads a change, which has to be next.
async fn next_change(events: &mut Events) -> (EntityState, bool) {
    match next(events).await {
        Event::StateChanged { entity, time_fired } => (entity, time_fired.is_some()),
        other => panic!("no change: {other:?}"),
    }
}

/// Connects, and reads the events up to [`Event::Ready`].
async fn usable(config: Config) -> (ha_client::HaClient, Events) {
    let (client, mut events) = connect(config);
    let authenticated = next(&mut events).await;
    assert!(matches!(authenticated, Event::Authenticated { .. }));
    let ready = Event::Ready { component: false };
    assert_eq!(next(&mut events).await, ready);
    (client, events)
}

#[tokio::test]
async fn the_used_entities_are_followed_and_nothing_else_is_read() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({"brightness": 128}));
    ha.set_state("light.den", "on", json!({}));
    let used = only(&["light.kitchen", "assist", "switch.desk_lamp"]);
    let (_client, mut events) = usable(using(&ha, used)).await;
    let expected = first(&[("light.kitchen", "on")], &["switch.desk_lamp"], false);
    assert_eq!(next_first(&mut events).await.1, expected);

    ha.set_state("light.den", "off", json!({}));
    ha.set_state("light.kitchen", "on", json!({"brightness": 200}));
    let (entity, timed) = next_change(&mut events).await;
    assert_eq!(entity.entity_id, "light.kitchen");
    assert_eq!(entity.state, "on");
    assert_eq!(entity.attributes["brightness"], 200);
    assert!(timed);
    ha.set_state("switch.desk_lamp", "off", json!({}));
    let (entity, _) = next_change(&mut events).await;
    assert_eq!(entity.entity_id, "switch.desk_lamp");
    ha.remove_state("light.kitchen");
    let entity_id = "light.kitchen".to_owned();
    assert_eq!(next(&mut events).await, Event::Removed { entity_id });

    let sent = ha.messages(SUBSCRIBE);
    assert_eq!(sent.len(), 1);
    let named = json!(["light.kitchen", "switch.desk_lamp"]);
    assert_eq!(sent[0]["entity_ids"], named);
    let loading = ha.messages("subscribe_events");
    assert_eq!(loading.len(), 1);
    assert_eq!(loading[0]["event_type"], "component_loaded");
    assert_eq!(ha.messages("get_states"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_remote_subscribed_to_all_follows_every_entity() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_state("light.den", "off", json!({}));
    let (_client, mut events) = usable(using(&ha, all())).await;
    let states = [("light.den", "off"), ("light.kitchen", "on")];
    let expected = first(&states, &[], true);
    assert_eq!(next_first(&mut events).await.1, expected);
    assert_eq!(ha.messages(SUBSCRIBE)[0].get("entity_ids"), None);
    ha.set_state("light.hall", "on", json!({}));
    assert_eq!(next_change(&mut events).await.0.entity_id, "light.hall");
}

#[tokio::test]
async fn without_a_used_entity_the_connection_is_ready_and_nothing_is_followed() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    let (client, mut events) = usable(using(&ha, only(&["assist"]))).await;
    let nothing = first(&[], &[], false);
    assert_eq!(next_first(&mut events).await.1, nothing);
    ha.expect_message("subscribe_events").await;
    assert_eq!(ha.messages(SUBSCRIBE), Vec::<Value>::new());

    // The whole list can be read all the same.
    let key = client.new_key();
    client.get_states(key, Vec::new()).await.expect("sent");
    match next(&mut events).await {
        Event::States { states, .. } => assert_eq!(states[0].entity_id, "light.kitchen"),
        other => panic!("no states: {other:?}"),
    }
}

#[tokio::test]
async fn another_set_replaces_the_subscription() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_state("light.den", "off", json!({}));
    let (client, mut events) = ready(config(&ha)).await;
    let used = only(&["light.kitchen", "light.den"]);
    let revision = client.set_subscribed_entities(used).await.expect("set");
    let (of, states) = next_first(&mut events).await;
    assert_eq!(of, revision);
    let expected = [("light.den", "off"), ("light.kitchen", "on")];
    assert_eq!(states, first(&expected, &[], false));

    let sent = ha.messages(SUBSCRIBE);
    let ended = ha.messages(UNSUBSCRIBE);
    assert_eq!((sent.len(), ended.len()), (2, 1));
    assert_eq!(ended[0]["subscription"], sent[0]["id"]);
    assert!(ended[0]["id"].as_u64() < sent[1]["id"].as_u64());

    // Reported once, and not by the subscription before as well.
    ha.set_state("light.kitchen", "1", json!({}));
    ha.set_state("light.kitchen", "2", json!({}));
    assert_eq!(next_change(&mut events).await.0.state, "1");
    assert_eq!(next_change(&mut events).await.0.state, "2");

    // The same set in another order.
    let used = only(&["light.den", "light.kitchen", "assist"]);
    let same = client.set_subscribed_entities(used).await;
    assert_eq!(same, Ok(revision));
    // The last entity is gone.
    let none = client.set_subscribed_entities(only(&[])).await;
    let (of, states) = next_first(&mut events).await;
    assert_eq!((Ok(of), states), (none, first(&[], &[], false)));
    assert!(of > revision);
    ha.expect_message(UNSUBSCRIBE).await;
    assert_eq!(ha.messages(SUBSCRIBE).len(), 2);
}

#[tokio::test]
async fn the_last_of_several_sets_is_sent_after_the_answer() {
    let ha = FakeHa::start().await;
    ha.set_state("light.den", "off", json!({}));
    ha.hold(SUBSCRIBE);
    let (client, mut events) = connect(config(&ha));
    next(&mut events).await;
    ha.expect_message(SUBSCRIBE).await;
    let mut last = None;
    for used in [&["light.hall"][..], &["light.den", "light.hall"]] {
        let revision = client.set_subscribed_entities(only(used)).await;
        last = Some(revision.expect("set"));
    }
    assert_eq!(ha.messages(SUBSCRIBE).len(), 1);

    ha.release(SUBSCRIBE);
    let ready = Event::Ready { component: false };
    assert_eq!(next(&mut events).await, ready);
    // The first states of the kitchen were sent, but nobody wants them any more.
    let (of, states) = next_first(&mut events).await;
    assert_eq!(Some(of), last);
    let expected = first(&[("light.den", "off")], &["light.hall"], false);
    assert_eq!(states, expected);
    assert_eq!(ha.messages(SUBSCRIBE).len(), 2);
}

#[tokio::test]
async fn the_states_come_again_when_they_are_asked_for() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    let (client, mut events) = ready(config(&ha)).await;
    let revision = client.resubscribe().await.expect("sent");
    let (of, states) = next_first(&mut events).await;
    assert_eq!(of, revision);
    assert_eq!(states, first(&[("light.kitchen", "on")], &[], false));
    let sent = ha.messages(SUBSCRIBE);
    assert_eq!(sent.len(), 2);
    assert_eq!(ha.messages(UNSUBSCRIBE)[0]["subscription"], sent[0]["id"]);
}

#[tokio::test]
async fn a_component_that_is_loaded_ends_the_subscription() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    let (_client, mut events) = ready(config(&ha)).await;
    ha.expect_message("subscribe_events").await;
    ha.set_component(true);
    ha.load_component("unfoldedcircle");
    assert_eq!(next(&mut events).await, Event::ComponentFound);
    let component = ha
        .expect_message("unfoldedcircle/event/entities/subscribe")
        .await;
    let own = &ha.messages(SUBSCRIBE)[0];
    let ended = ha.messages(UNSUBSCRIBE);
    assert_eq!(ended[0]["subscription"], own["id"]);
    assert!(ended[0]["id"].as_u64() < component["id"].as_u64());
    // The change comes from the component only.
    ha.set_state("light.kitchen", "1", json!({}));
    ha.set_state("light.kitchen", "2", json!({}));
    assert_eq!(next_change(&mut events).await.0.state, "1");
    assert_eq!(next_change(&mut events).await.0.state, "2");
}

#[tokio::test]
async fn a_service_is_called_before_the_component_and_the_subscription_are_answered() {
    for (component, held) in [(true, "unfoldedcircle/info"), (false, SUBSCRIBE)] {
        let ha = FakeHa::start().await;
        ha.set_component(component);
        ha.hold(held);
        let (client, mut events) = connect(config(&ha));
        let authenticated = next(&mut events).await;
        assert!(matches!(authenticated, Event::Authenticated { .. }));
        let call = client.call_service("light", "turn_on", "light.kitchen", None);
        call.await.expect("sent");
        ha.expect_message("call_service").await;
        ha.release(held);
        assert_eq!(next(&mut events).await, Event::Ready { component });
    }
}

#[tokio::test]
async fn a_refused_subscription_closes_the_connection() {
    let ha = FakeHa::start().await;
    ha.answer_once(SUBSCRIBE, Answer::error("unknown_error", "Failed"));
    let (client, mut events) = connect(config(&ha));
    let reason = EndReason::Protocol(ProtocolError::SubscriptionRefused);
    assert_eq!(end(&mut events).await, reason);
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1007)));
    closed(&client).await;
}
