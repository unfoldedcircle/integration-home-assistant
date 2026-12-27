// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the client does with and without the component, as texts in and out of a connection.

use super::*;
use crate::Heartbeat;
use crate::config::tests::config;
use crate::core::tests::{Did, KEY, Run, secs};
use crate::core::{Command, EndReason, Event};

const INFO: &str = "unfoldedcircle/info";

/// Without a heartbeat, so that nothing but the component is a matter of time.
fn quiet() -> Config {
    Config {
        heartbeat: Heartbeat::Off,
        ..config()
    }
}

/// A connection on which the component answered the first request. The subscriptions are 2 and 3.
fn with_component() -> Run {
    let mut run = Run::authenticated(&quiet());
    run.accept(1);
    run.accept(2);
    run.accept(3);
    run.did();
    run
}

fn get_states(run: &mut Run, key: Key, entity_ids: &[&str]) {
    let entity_ids = entity_ids.iter().map(|&id| id.to_owned()).collect();
    run.command(Command::GetStates { key, entity_ids });
}

fn set_entities(run: &mut Run, entities: &[&str]) {
    let entities: Vec<String> = entities.iter().map(|&id| id.to_owned()).collect();
    run.command(Command::SetSubscribedEntities(entities.into()));
}

fn configure(id: u32, client_id: &str) -> Value {
    json!({
        "id": id,
        "type": "unfoldedcircle/event/configure/subscribe",
        "data": {"client_id": client_id, "version": "1.2.3"},
    })
}

fn entities(id: u32, client_id: &str, entities: &[&str]) -> Value {
    json!({
        "id": id,
        "type": "unfoldedcircle/event/entities/subscribe",
        "data": {"client_id": client_id, "entities": entities},
    })
}

fn unsubscribe(id: u32, what: &str, client_id: &str, subscription: u32) -> Value {
    json!({
        "id": id,
        "type": format!("unfoldedcircle/event/{what}/unsubscribe"),
        "data": {"client_id": client_id, "subscription_id": subscription},
    })
}

fn info(id: u32) -> Value {
    json!({"id": id, "type": INFO})
}

fn state(entity_id: &str, state: &str) -> EntityState {
    EntityState {
        entity_id: entity_id.to_owned(),
        state: state.to_owned(),
        attributes: Fields::new(),
    }
}

/// A state as Home Assistant sends it.
fn sent_state(entity_id: &str, state: &str) -> Value {
    json!({"entity_id": entity_id, "state": state, "attributes": {}, "context": {"id": "1"}})
}

/// A change of a state as the component sends it.
fn change(entity_id: &str, state: &str) -> Value {
    let new_state = sent_state(entity_id, state);
    json!({"data": {"entity_id": entity_id, "new_state": new_state}})
}

/// A change of a state in the short form of the own subscription.
fn short_change(entity_id: &str, state: &str) -> Value {
    json!({"c": {entity_id: {"+": {"s": state}}}})
}

fn changed(entity_id: &str, new: &str) -> Event {
    Event::StateChanged {
        entity: state(entity_id, new),
        time_fired: None,
    }
}

// The source of state changes

#[test]
fn a_component_that_answers_gets_the_subscriptions() {
    let mut run = Run::authenticated(&quiet());
    run.did();
    run.accept(1);
    let expected = [
        Did::Emit(Event::Ready { component: true }),
        Did::Send(configure(2, "remote-kitchen")),
        Did::Send(entities(3, "remote-kitchen", &["light.kitchen"])),
    ];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_component_found_later_replaces_the_own_subscriptions() {
    let mut run = Run::ready(&quiet());
    run.wait(secs(5));
    assert_eq!(run.sent(), [info(4)]);
    run.accept(4);
    let own = |id: u32, subscription: u32| json!({"id": id, "type": "unsubscribe_events", "subscription": subscription});
    let did = run.did();
    assert_eq!(did[0], Did::Emit(Event::ComponentFound));
    let sent = [
        own(5, 2),
        own(6, 3),
        configure(7, "remote-kitchen"),
        entities(8, "remote-kitchen", &["light.kitchen"]),
    ];
    assert_eq!(did[1..], sent.map(Did::Send));

    // An event of the own subscription that was still on its way.
    run.event(2, short_change("light.kitchen", "off"));
    run.event(8, change("light.kitchen", "on"));
    assert_eq!(run.events(), [changed("light.kitchen", "on")]);
}

#[test]
fn a_component_found_before_the_own_subscription_is_confirmed_makes_the_connection_ready_once() {
    let mut run = Run::authenticated(&quiet());
    run.refuse(1);
    run.wait(secs(5));
    run.did();
    run.accept(4);
    assert_eq!(run.events(), [Event::Ready { component: true }]);
    run.accept(2);
    assert_eq!(run.events(), []);
}

#[test]
fn a_second_refusal_does_not_subscribe_again() {
    let mut run = Run::ready(&quiet());
    run.wait(secs(5));
    run.did();
    run.refuse(4);
    assert_eq!(run.did(), []);
}

#[test]
fn a_refused_subscription_of_the_component_keeps_the_connection() {
    let mut run = Run::authenticated(&quiet());
    run.accept(1);
    run.did();
    run.refuse(2);
    run.refuse(3);
    assert_eq!(run.did(), []);
    // There is nothing to unsubscribe from.
    set_entities(&mut run, &[]);
    let expected = [
        configure(4, "remote-kitchen"),
        entities(5, "remote-kitchen", &[]),
    ];
    assert_eq!(run.sent(), expected);
}

// The name and the entities of the Remote

#[test]
fn changed_entities_replace_both_subscriptions() {
    let mut run = with_component();
    set_entities(&mut run, &["light.kitchen", "switch.desk_lamp"]);
    let name = "remote-kitchen";
    let expected = [
        unsubscribe(4, "configure", name, 2),
        configure(5, name),
        unsubscribe(6, "entities", name, 3),
        entities(7, name, &["light.kitchen", "switch.desk_lamp"]),
    ];
    assert_eq!(run.sent(), expected);
}

#[test]
fn a_changed_name_renews_the_configuration_subscription() {
    let mut run = Run::authenticated(&Config {
        remote_name: String::new(),
        ..quiet()
    });
    run.accept(1);
    let expected = [configure(2, ""), entities(3, "", &["light.kitchen"])];
    assert_eq!(run.sent()[2..], expected);

    run.command(Command::SetRemoteName("remote-kitchen".to_owned()));
    let expected = [
        unsubscribe(4, "configure", "remote-kitchen", 2),
        configure(5, "remote-kitchen"),
    ];
    assert_eq!(run.sent(), expected);
}

#[test]
fn what_is_set_without_the_component_is_used_when_it_is_found() {
    let mut run = Run::new(&quiet());
    run.command(Command::SetRemoteName("remote-den".to_owned()));
    run.input(crate::core::Input::Opened);
    run.text(json!({"type": "auth_required"}));
    run.text(json!({"type": "auth_ok"}));
    run.refuse(1);
    run.accept(2);
    run.did();
    set_entities(&mut run, &["light.den"]);
    run.did();

    run.wait(secs(5));
    run.accept(6);
    let sent = run.sent();
    let expected = [
        configure(9, "remote-den"),
        entities(10, "remote-den", &["light.den"]),
    ];
    assert_eq!(sent[sent.len() - 2..], expected);
}

// States

#[test]
fn without_the_component_all_states_are_requested_after_asking_for_it() {
    let mut run = Run::ready(&quiet());
    get_states(&mut run, KEY, &["light.kitchen"]);
    let expected = [info(4), json!({"id": 5, "type": "get_states"})];
    assert_eq!(run.sent(), expected);
}

#[test]
fn with_the_component_the_listed_states_are_requested() {
    let mut run = with_component();
    get_states(&mut run, KEY, &["light.kitchen"]);
    let expected = json!({
        "id": 4,
        "type": "unfoldedcircle/entities/states",
        "data": {"entity_ids": ["light.kitchen"], "client_id": "remote-kitchen"},
    });
    assert_eq!(run.sent(), [expected]);
}

#[test]
fn states_and_changes_are_reported_in_the_order_of_home_assistant() {
    let mut run = Run::ready(&quiet());
    get_states(&mut run, KEY, &[]);
    run.did();
    run.event(2, short_change("light.kitchen", "off"));
    let states = json!([sent_state("light.kitchen", "off")]);
    run.text(json!({"id": 5, "type": "result", "success": true, "result": states}));
    run.event(2, short_change("light.kitchen", "on"));
    let expected = [
        changed("light.kitchen", "off"),
        Event::States {
            key: KEY,
            states: vec![state("light.kitchen", "off")],
        },
        changed("light.kitchen", "on"),
    ];
    assert_eq!(run.events(), expected);
}

#[test]
fn a_newer_states_request_replaces_the_one_before() {
    let mut run = with_component();
    get_states(&mut run, KEY, &[]);
    let newer = Key::new(2);
    get_states(&mut run, newer, &[]);
    assert_eq!(run.events(), [Event::StatesReplaced { key: KEY }]);
    run.text(json!({"id": 4, "type": "result", "success": true, "result": []}));
    run.text(json!({"id": 5, "type": "result", "success": true, "result": []}));
    let states = Vec::new();
    assert_eq!(run.events(), [Event::States { key: newer, states }]);
}

#[test]
fn a_refused_states_request_ends_the_connection() {
    for (mut run, id) in [(Run::ready(&quiet()), 5), (with_component(), 4)] {
        get_states(&mut run, KEY, &[]);
        run.did();
        run.refuse(id);
        let reason = EndReason::Protocol(ProtocolError::StatesRefused);
        assert_eq!(run.did(), [Did::Close(1007, ""), Did::End(reason)]);
    }
}

#[test]
fn a_state_without_a_valid_identifier_or_attributes_is_left_out() {
    let mut run = with_component();
    get_states(&mut run, KEY, &[]);
    run.did();
    let states = json!([
        sent_state("light.kitchen", "on"),
        sent_state("nodot", "on"),
        {"state": "on", "attributes": {}},
        {"entity_id": "light.den", "state": "on"},
        "text",
        {"entity_id": "light.hall", "state": 5, "attributes": {}},
    ]);
    run.text(json!({"id": 4, "type": "result", "success": true, "result": states}));
    let expected = Event::States {
        key: KEY,
        states: vec![state("light.kitchen", "on"), state("light.hall", "")],
    };
    assert_eq!(run.events(), [expected]);
}

#[test]
fn an_answer_without_a_list_is_no_event() {
    let mut run = with_component();
    get_states(&mut run, KEY, &[]);
    run.did();
    run.accept(4);
    assert_eq!(run.did(), []);
}

// Events

#[test]
fn a_change_has_the_state_the_attributes_and_the_time() {
    let mut run = with_component();
    let mut event = change("light.kitchen", "on");
    event["data"]["new_state"]["attributes"] = json!({"brightness": 120});
    event["time_fired"] = json!("2026-12-23T10:00:00.5+00:00");
    run.event(3, event);
    let events = run.events();
    let [Event::StateChanged { entity, time_fired }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(entity.attributes["brightness"], 120);
    let time = time_fired.expect("a time").unix_timestamp_nanos();
    assert_eq!(time, 1_798_020_000_500_000_000);
}

#[test]
fn a_state_can_become_empty() {
    let mut run = with_component();
    run.event(3, change("sensor.message", ""));
    let events = run.events();
    let [Event::StateChanged { entity, .. }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(entity.state, "");
}

#[test]
fn a_removed_entity_has_no_new_state() {
    let mut run = with_component();
    let mut removed = change("switch.desk_lamp", "on");
    removed["data"]["new_state"] = Value::Null;
    run.event(3, removed);
    let entity_id = "switch.desk_lamp".to_owned();
    assert_eq!(run.events(), [Event::Removed { entity_id }]);
}

#[test]
fn an_event_that_is_no_change_of_a_state_is_ignored() {
    let mut run = with_component();
    let mut without = change("switch.desk_lamp", "on");
    without["data"]
        .as_object_mut()
        .expect("data")
        .remove("new_state");
    let mut number = change("light.kitchen", "on");
    number["data"]["new_state"]["state"] = json!(5);
    let mut attributes = change("light.kitchen", "on");
    attributes["data"]["new_state"]["attributes"] = json!([]);
    let ignored = [
        without,
        number,
        attributes,
        change("nodot", "on"),
        json!({}),
        Value::Null,
        json!("text"),
    ];
    for event in ignored {
        run.event(3, event);
        assert_eq!(run.did(), []);
    }
}

#[test]
fn the_choice_of_a_user_is_a_list_of_states() {
    let mut run = with_component();
    let chosen = json!([sent_state("light.kitchen", "on")]);
    run.event(2, json!({"data": chosen}));
    let expected = Event::ComponentEntities(vec![state("light.kitchen", "on")]);
    assert_eq!(run.events(), [expected]);
    for event in [json!({"data": {}}), json!({}), json!([])] {
        run.event(2, event);
        assert_eq!(run.did(), []);
    }
}

// Asking again

/// Refuses each request for the component during `time`, and returns when they were sent, in
/// seconds from now.
fn asked(run: &mut Run, time: u64) -> Vec<u64> {
    let mut asked = Vec::new();
    for second in 1..=time {
        run.wait(secs(1));
        for message in run.sent() {
            assert_eq!(message["type"], INFO);
            asked.push(second);
            let id = message["id"].as_u64().expect("a number");
            run.refuse(u32::try_from(id).expect("an identifier"));
        }
    }
    asked
}

#[test]
fn an_hour_without_the_component_has_eight_requests() {
    // The first one was sent with the authentication.
    let mut run = Run::ready(&quiet());
    let expected = [5, 15, 35, 75, 155, 315, 635];
    assert_eq!(asked(&mut run, 3600), expected);
}

#[test]
fn a_component_that_is_found_is_not_asked_for_again() {
    let mut run = Run::authenticated(&quiet());
    run.accept(1);
    run.did();
    assert_eq!(asked(&mut run, 3600), Vec::<u64>::new());

    let mut run = Run::ready(&quiet());
    run.wait(secs(5));
    run.accept(4);
    run.did();
    assert_eq!(asked(&mut run, 3600), Vec::<u64>::new());
    get_states(&mut run, KEY, &[]);
    assert_eq!(run.sent()[0]["type"], "unfoldedcircle/entities/states");
}

#[test]
fn a_request_for_another_reason_does_not_change_the_repeats() {
    let mut run = Run::ready(&quiet());
    run.wait(secs(3));
    get_states(&mut run, KEY, &[]);
    assert_eq!(run.sent()[0], info(4));
    run.refuse(4);
    assert_eq!(asked(&mut run, 3600), [2, 12, 32, 72, 152, 312, 632]);
}

#[test]
fn an_answer_to_a_replaced_request_is_ignored() {
    let mut run = Run::ready(&quiet());
    run.wait(secs(15));
    assert_eq!(run.sent(), [info(4), info(5)]);
    run.accept(4);
    assert_eq!(run.did(), []);
    run.accept(5);
    assert_eq!(run.did()[0], Did::Emit(Event::ComponentFound));
}

#[test]
fn the_loaded_component_is_asked_for_and_another_one_is_not() {
    let mut run = Run::ready(&quiet());
    assert_eq!(asked(&mut run, 1200).len(), 7);
    let loaded =
        |name: &str| json!({"event_type": "component_loaded", "data": {"component": name}});
    run.event(3, loaded("zeroconf"));
    assert_eq!(run.did(), []);
    run.event(3, loaded("unfoldedcircle"));
    assert_eq!(run.sent(), [info(11)]);
}

#[test]
fn a_refused_subscription_to_the_loading_keeps_the_connection_and_is_not_repeated() {
    let mut run = Run::authenticated(&quiet());
    run.refuse(1);
    run.accept(2);
    run.did();
    run.refuse(3);
    assert_eq!(run.did(), []);
    assert_eq!(asked(&mut run, 5), [5]);
    run.wait(secs(10));
    assert_eq!(run.sent(), [info(5)]);
    run.accept(5);
    // Only the subscription that exists is ended.
    let ended: Vec<Value> = run.sent();
    assert_eq!(ended[0]["subscription"], 2);
    assert_eq!(ended[1], configure(7, "remote-kitchen"));
}
