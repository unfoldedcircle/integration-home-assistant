// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The own subscription, as texts in and out of a connection.

use serde_json::json;

use super::*;
use crate::config::tests::config;
use crate::core::tests::{Did, KEY, Run, secs};
use crate::core::{Command, Event};
use crate::{Config, EndReason, EntityState, Heartbeat, ProtocolError};

const KITCHEN: &str = "light.kitchen";
const LAMP: &str = "switch.desk_lamp";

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

/// Without a heartbeat, so that nothing but the subscription and the component is a matter of time.
fn using(used: UsedEntities) -> Config {
    Config {
        heartbeat: Heartbeat::Off,
        subscribed_entities: used,
        ..config()
    }
}

/// A connection without the component whose subscription, with the identifier 2, has no answer yet.
fn asked(used: UsedEntities) -> Run {
    let mut run = Run::authenticated(&using(used));
    run.refuse(1);
    run.accept(3);
    run.did();
    run
}

/// The same with the answer, but without the first states.
fn confirmed(used: UsedEntities) -> Run {
    let mut run = asked(used);
    run.accept(2);
    run.did();
    run
}

/// The same with the first states of the kitchen and nothing else.
fn following(used: UsedEntities) -> Run {
    let mut run = confirmed(used);
    run.event(2, added(KITCHEN, "off"));
    run.did();
    run
}

fn set(run: &mut Run, used: UsedEntities) {
    run.command(Command::SetSubscribedEntities(used));
}

fn subscribe(id: u32, entities: &[&str]) -> Value {
    json!({"id": id, "type": "subscribe_entities", "entity_ids": entities})
}

fn unsubscribe(id: u32, subscription: u32) -> Value {
    json!({"id": id, "type": "unsubscribe_events", "subscription": subscription})
}

fn loading(id: u32) -> Value {
    json!({"id": id, "type": "subscribe_events", "event_type": "component_loaded"})
}

/// A whole state in the short form.
fn added(entity_id: &str, state: &str) -> Value {
    json!({"a": {entity_id: {"s": state, "a": {}, "c": "1", "lc": 1.5}}})
}

fn changed(entity_id: &str, state: &str) -> Value {
    json!({"c": {entity_id: {"+": {"s": state, "c": "1"}}}})
}

fn state(entity_id: &str, state: &str) -> EntityState {
    EntityState {
        entity_id: entity_id.to_owned(),
        state: state.to_owned(),
        attributes: Fields::new(),
    }
}

/// The event for a change without a time.
fn reported(entity_id: &str, new: &str) -> Event {
    Event::StateChanged {
        entity: state(entity_id, new),
        time_fired: None,
    }
}

/// The first states, of the named entities.
fn first(revision: u64, states: &[EntityState], missing: &[&str]) -> Event {
    Event::FirstStates {
        revision: Revision(revision),
        states: states.to_vec(),
        missing: missing.iter().map(|&id| id.to_owned()).collect(),
        whole: false,
    }
}

fn resolved(ticket: u64, revision: u64) -> Did {
    Did::Resolve(ticket, Ok(revision.into()))
}

const READY: Event = Event::Ready { component: false };

// What is named

#[test]
fn the_used_entities_are_named_sorted_and_once() {
    let mut run = Run::authenticated(&using(only(&[LAMP, KITCHEN, LAMP])));
    run.did();
    run.refuse(1);
    assert_eq!(run.sent(), [subscribe(2, &[KITCHEN, LAMP]), loading(3)]);
}

#[test]
fn all_entities_have_no_list() {
    // The entities of another Remote are among them.
    let used = UsedEntities {
        all: true,
        ..only(&[LAMP])
    };
    let mut run = Run::authenticated(&using(used));
    run.did();
    run.refuse(1);
    let expected = [json!({"id": 2, "type": "subscribe_entities"}), loading(3)];
    assert_eq!(run.sent(), expected);

    run.accept(2);
    run.event(2, added(KITCHEN, "on"));
    let whole = Event::FirstStates {
        revision: Revision(0),
        states: vec![state(KITCHEN, "on")],
        missing: Vec::new(),
        whole: true,
    };
    assert_eq!(run.events(), [READY, whole]);
}

#[test]
fn without_a_used_entity_there_is_no_subscription_and_the_connection_is_ready() {
    for used in [only(&[]), only(&["assist"]), only(&["Light.Kitchen"])] {
        let mut run = Run::authenticated(&using(used));
        run.did();
        run.refuse(1);
        let expected = [
            Did::Emit(READY),
            Did::Emit(first(0, &[], &[])),
            Did::Send(loading(2)),
        ];
        assert_eq!(run.did(), expected);
        run.accept(2);
        // Nothing is waited for: only the component is asked for again.
        run.wait(secs(120));
        assert!(
            run.sent()
                .iter()
                .all(|m| m["type"] == "unfoldedcircle/info")
        );
    }
}

#[test]
fn the_voice_assistant_is_neither_named_nor_missing() {
    let mut run = Run::authenticated(&using(only(&["assist", KITCHEN])));
    run.did();
    run.refuse(1);
    assert_eq!(run.sent()[0], subscribe(2, &[KITCHEN]));
    run.accept(2);
    run.did();
    run.event(2, json!({"a": {}}));
    assert_eq!(run.events(), [first(0, &[], &[KITCHEN])]);
}

#[test]
fn an_identifier_is_valid_as_in_home_assistant() {
    for valid in ["light.kitchen", "a.b", "1.2", "my_light.den_2"] {
        assert!(is_valid(valid), "{valid}");
    }
    let invalid = [
        "",
        "assist",
        ".",
        "light.",
        ".kitchen",
        "light.a.b",
        "Light.kitchen",
        "light.Kitchen",
        "light.küche",
        "light.my den",
        "light.my-den",
        "_light.den",
        "light_.den",
        "light._den",
        "light.den_",
        "li__ght.den",
        "light.d__en",
        "light.den\n",
    ];
    for invalid in invalid {
        assert!(!is_valid(invalid), "{invalid}");
    }
}

// The events

#[test]
fn the_first_states_are_one_event_with_the_missing_entities_after_the_answer() {
    let mut run = asked(only(&[KITCHEN, "light.gone", LAMP]));
    run.accept(2);
    assert_eq!(run.events(), [READY]);
    let mut both = added(KITCHEN, "on");
    both["a"][LAMP] = json!({"s": "off", "a": {}});
    run.event(2, both);
    let states = [state(KITCHEN, "on"), state(LAMP, "off")];
    assert_eq!(run.did(), [Did::Emit(first(0, &states, &["light.gone"]))]);
}

#[test]
fn a_change_is_added_to_the_last_state_and_has_its_time() {
    let mut run = confirmed(only(&[KITCHEN]));
    let attributes = json!({"brightness": 128, "color_temp": 3000});
    run.event(2, json!({"a": {KITCHEN: {"s": "on", "a": attributes}}}));
    run.did();
    let new = json!({"a": {"brightness": 200}, "lu": 1_798_366_896.5});
    run.event(2, json!({"c": {KITCHEN: {"+": new}}}));
    let events = run.events();
    let [Event::StateChanged { entity, time_fired }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(entity.state, "on");
    let attributes = json!({"brightness": 200, "color_temp": 3000});
    assert_eq!(Value::Object(entity.attributes.clone()), attributes);
    let time = time_fired.expect("a time").unix_timestamp_nanos();
    assert_eq!(time, 1_798_366_896_500_000_000);
}

#[test]
fn an_entity_that_is_added_or_removed_later_is_reported() {
    let mut run = following(only(&[KITCHEN, LAMP]));
    run.event(2, added(LAMP, "off"));
    assert_eq!(run.events(), [reported(LAMP, "off")]);
    run.event(2, json!({"r": [LAMP]}));
    let entity_id = LAMP.to_owned();
    assert_eq!(run.events(), [Event::Removed { entity_id }]);
}

#[test]
fn nothing_is_reported_before_the_answer_and_the_first_states() {
    let mut run = asked(only(&[KITCHEN]));
    run.event(2, added(KITCHEN, "early"));
    assert_eq!(run.did(), []);
    run.accept(2);
    run.did();
    for event in [changed(KITCHEN, "on"), json!({"r": [KITCHEN]}), json!(5)] {
        run.event(2, event);
        assert_eq!(run.did(), []);
    }
    run.event(2, added(KITCHEN, "on"));
    assert_eq!(run.events(), [first(0, &[state(KITCHEN, "on")], &[])]);
}

// Another set

#[test]
fn a_changed_set_replaces_the_subscription() {
    let mut run = following(only(&[KITCHEN]));
    set(&mut run, only(&[KITCHEN, LAMP]));
    let expected = [
        resolved(1, 1),
        Did::Send(unsubscribe(4, 2)),
        Did::Send(subscribe(5, &[KITCHEN, LAMP])),
    ];
    assert_eq!(run.did(), expected);

    // What was still on its way, and the answer to the end of the subscription.
    run.event(2, changed(KITCHEN, "on"));
    run.accept(4);
    assert_eq!(run.did(), []);
    run.accept(5);
    assert_eq!(run.did(), []);
    run.event(5, added(LAMP, "on"));
    let states = [state(LAMP, "on")];
    assert_eq!(run.events(), [first(1, &states, &[KITCHEN])]);
    // Its state is not kept from the subscription before.
    run.event(5, changed(KITCHEN, "on"));
    assert_eq!(run.did(), []);
}

#[test]
fn a_set_that_is_the_same_for_home_assistant_sends_nothing() {
    let mut run = following(only(&[KITCHEN, LAMP]));
    let same = [
        only(&[LAMP, KITCHEN]),
        only(&[KITCHEN, LAMP, KITCHEN]),
        only(&["assist", KITCHEN, LAMP, "Light.Den"]),
    ];
    for (ticket, used) in (1..).zip(same) {
        set(&mut run, used);
        assert_eq!(run.did(), [resolved(ticket, 0)]);
    }
}

#[test]
fn the_subscription_only_ends_with_the_last_used_entity_and_starts_with_the_next() {
    let mut run = following(only(&[KITCHEN]));
    set(&mut run, only(&["assist"]));
    let expected = [
        Did::Emit(first(1, &[], &[])),
        resolved(1, 1),
        Did::Send(unsubscribe(4, 2)),
    ];
    assert_eq!(run.did(), expected);
    set(&mut run, only(&[]));
    assert_eq!(run.did(), [resolved(2, 1)]);
    set(&mut run, only(&[LAMP]));
    let expected = [resolved(3, 2), Did::Send(subscribe(5, &[LAMP]))];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_remote_that_subscribes_to_all_replaces_the_list_and_back() {
    let mut run = following(only(&[KITCHEN]));
    set(&mut run, all());
    let everything = json!({"id": 5, "type": "subscribe_entities"});
    assert_eq!(run.sent(), [unsubscribe(4, 2), everything]);
    run.accept(5);
    set(&mut run, only(&[KITCHEN]));
    assert_eq!(run.sent(), [unsubscribe(6, 5), subscribe(7, &[KITCHEN])]);
}

#[test]
fn a_set_that_changes_twice_before_the_answer_is_sent_once_after_it() {
    let mut run = asked(only(&[KITCHEN]));
    set(&mut run, only(&["light.den"]));
    set(&mut run, only(&[LAMP]));
    assert_eq!(run.did(), [resolved(1, 1), resolved(2, 2)]);
    run.accept(2);
    let expected = [
        Did::Emit(READY),
        Did::Send(unsubscribe(4, 2)),
        Did::Send(subscribe(5, &[LAMP])),
    ];
    assert_eq!(run.did(), expected);

    // The same for the replacement.
    set(&mut run, only(&[KITCHEN, LAMP]));
    run.event(2, added(KITCHEN, "on"));
    assert_eq!(run.did(), [resolved(3, 3)]);
    run.accept(5);
    let expected = [unsubscribe(6, 5), subscribe(7, &[KITCHEN, LAMP])];
    assert_eq!(run.did(), expected.map(Did::Send));
}

#[test]
fn a_set_that_changes_back_before_the_answer_sends_nothing() {
    let mut run = asked(only(&[KITCHEN]));
    set(&mut run, only(&[LAMP]));
    set(&mut run, only(&[KITCHEN]));
    run.accept(2);
    assert_eq!(run.sent(), Vec::<Value>::new());
    run.event(2, added(KITCHEN, "on"));
    // It answers both.
    assert_eq!(run.events(), [first(2, &[state(KITCHEN, "on")], &[])]);
}

#[test]
fn a_last_used_entity_that_goes_before_the_answer_ends_the_subscription_after_it() {
    let mut run = asked(only(&[KITCHEN]));
    set(&mut run, only(&[]));
    assert_eq!(run.did(), [resolved(1, 1)]);
    run.accept(2);
    let expected = [
        Did::Emit(READY),
        Did::Emit(first(1, &[], &[])),
        Did::Send(unsubscribe(4, 2)),
    ];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_set_that_changes_before_the_first_states_does_not_wait_for_them() {
    let mut run = confirmed(only(&[KITCHEN]));
    set(&mut run, only(&[LAMP]));
    assert_eq!(run.sent(), [unsubscribe(4, 2), subscribe(5, &[LAMP])]);
    run.event(2, added(KITCHEN, "on"));
    assert_eq!(run.did(), []);
}

#[test]
fn a_set_that_changes_before_the_component_is_asked_for_is_the_one_that_is_sent() {
    let mut run = Run::new(&using(only(&[KITCHEN])));
    set(&mut run, only(&["light.den"]));
    run.input(crate::core::Input::Opened);
    run.text(json!({"type": "auth_ok"}));
    set(&mut run, only(&[LAMP]));
    run.did();
    run.refuse(1);
    assert_eq!(run.sent()[0], subscribe(2, &[LAMP]));
    run.accept(2);
    run.did();
    run.event(2, added(LAMP, "on"));
    assert_eq!(run.events(), [first(2, &[state(LAMP, "on")], &[])]);
}

// The same set again

#[test]
fn the_same_set_is_sent_again_when_it_is_asked_for() {
    let mut run = following(only(&[KITCHEN]));
    run.command(Command::Resubscribe);
    let expected = [
        resolved(1, 1),
        Did::Send(unsubscribe(4, 2)),
        Did::Send(subscribe(5, &[KITCHEN])),
    ];
    assert_eq!(run.did(), expected);
    run.accept(5);
    run.event(5, added(KITCHEN, "on"));
    assert_eq!(run.events(), [first(1, &[state(KITCHEN, "on")], &[])]);
}

#[test]
fn first_states_that_are_on_their_way_are_not_asked_for_again() {
    let mut replaced = following(only(&[LAMP]));
    set(&mut replaced, only(&[KITCHEN]));
    let mut waits = asked(only(&[LAMP]));
    set(&mut waits, only(&[KITCHEN]));
    let runs = [
        (asked(only(&[KITCHEN])), 0),
        (confirmed(only(&[KITCHEN])), 0),
        (replaced, 1),
        (waits, 1),
    ];
    for (mut run, revision) in runs {
        run.did();
        let ticket = run.command(Command::Resubscribe);
        assert_eq!(run.did(), [resolved(ticket, revision)]);
    }
}

#[test]
fn a_replacement_that_waits_takes_the_request_for_the_same_set_with_it() {
    let mut run = asked(only(&[LAMP]));
    set(&mut run, only(&[KITCHEN]));
    run.command(Command::Resubscribe);
    run.accept(2);
    assert_eq!(run.sent(), [unsubscribe(4, 2), subscribe(5, &[KITCHEN])]);
    run.accept(5);
    run.event(5, added(KITCHEN, "on"));
    assert_eq!(run.events(), [first(1, &[state(KITCHEN, "on")], &[])]);
    assert_eq!(run.sent(), Vec::<Value>::new());
}

#[test]
fn without_an_own_subscription_there_is_nothing_to_send_again() {
    let mut early = Run::authenticated(&using(only(&[KITCHEN])));
    early.did();
    let mut unused = Run::authenticated(&using(only(&[])));
    unused.refuse(1);
    unused.did();
    let mut component = Run::authenticated(&using(only(&[KITCHEN])));
    component.accept(1);
    component.did();
    for mut run in [early, unused, component] {
        run.command(Command::Resubscribe);
        assert_eq!(run.did(), [resolved(1, 0)]);
    }
}

// The component

#[test]
fn a_component_that_is_found_ends_the_subscription_wherever_it_is() {
    // The second one is being replaced: the identifier 5 is the new subscription.
    let mut replaced = following(only(&[KITCHEN]));
    set(&mut replaced, only(&[LAMP]));
    // The new set still waits for the answer to the first one.
    let mut waits = asked(only(&[KITCHEN]));
    set(&mut waits, only(&[LAMP]));
    let runs = [
        (asked(only(&[LAMP])), 2),
        (confirmed(only(&[LAMP])), 2),
        (following(only(&[LAMP])), 2),
        (replaced, 5),
        (waits, 2),
    ];
    for (mut run, own) in runs {
        run.wait(secs(5));
        let asked = run.sent().pop().expect("the request for the component");
        assert_eq!(asked["type"], "unfoldedcircle/info");
        let info = u32::try_from(asked["id"].as_u64().expect("a number")).expect("an identifier");
        run.accept(info);
        let sent = run.sent();
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[0], unsubscribe(info + 1, own));
        assert_eq!(sent[1], unsubscribe(info + 2, 3));
        assert_eq!(sent[2]["type"], "unfoldedcircle/event/configure/subscribe");
        assert_eq!(sent[3]["type"], "unfoldedcircle/event/entities/subscribe");
        assert_eq!(sent[3]["data"]["entities"], json!([LAMP]));

        // Its answer and its events come late, and nothing is waited for any more.
        run.accept(own);
        run.event(own, added(LAMP, "on"));
        run.event(own, changed(LAMP, "off"));
        run.wait(secs(120));
        assert_eq!(run.did(), []);

        // From now on, another set is for the component only.
        set(&mut run, only(&[KITCHEN]));
        run.command(Command::Resubscribe);
        let sent = run.sent();
        let own = |message: &Value| message["type"] == "subscribe_entities";
        assert_eq!((sent.len(), sent.iter().any(own)), (4, false));
    }
}

#[test]
fn the_component_gets_the_identifiers_as_they_are() {
    let mixed = ["switch.b", "assist", "light.a", "light.a"];
    let sets = [
        (only(&mixed), &mixed[..]),
        (only(&[]), &[]),
        (all(), &[]),
        // Another Remote uses this one.
        (
            UsedEntities {
                all: true,
                ..only(&[LAMP])
            },
            &[LAMP],
        ),
    ];
    for (used, expected) in sets {
        let mut run = Run::authenticated(&using(used.clone()));
        run.did();
        run.accept(1);
        let sent = run.sent();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1]["data"]["entities"], json!(expected));
        // Also a set that is the same.
        set(&mut run, used);
        let sent = run.sent();
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[3]["data"]["entities"], json!(expected));
    }
}

// What goes wrong

#[test]
fn a_refused_subscription_ends_the_connection() {
    let mut replaced = following(only(&[KITCHEN]));
    set(&mut replaced, only(&[LAMP]));
    for (mut run, id) in [(asked(only(&[KITCHEN])), 2), (replaced, 5)] {
        run.did();
        run.refuse(id);
        let reason = EndReason::Protocol(ProtocolError::SubscriptionRefused);
        assert_eq!(run.did(), [Did::Close(1007, ""), Did::End(reason)]);
    }
}

#[test]
fn a_refusal_of_an_ended_subscription_is_ignored() {
    let mut run = confirmed(only(&[KITCHEN]));
    set(&mut run, only(&[LAMP]));
    run.did();
    run.refuse(2);
    // That there was nothing to end.
    run.refuse(4);
    assert_eq!(run.did(), []);
}

/// The messages about entities that were sent during this time.
fn sent_within(run: &mut Run, seconds: u64) -> Vec<Value> {
    run.wait(secs(seconds));
    let mut sent = run.sent();
    sent.retain(|message| message["type"] != "unfoldedcircle/info");
    sent
}

#[test]
fn a_subscription_without_first_states_is_sent_again_after_a_minute() {
    for (mut run, ready) in [
        (asked(only(&[KITCHEN])), &[READY][..]),
        (confirmed(only(&[KITCHEN])), &[]),
    ] {
        assert_eq!(sent_within(&mut run, 59), Vec::<Value>::new());
        let sent = sent_within(&mut run, 1);
        // The request for the component was repeated three times.
        assert_eq!(sent, [unsubscribe(7, 2), subscribe(8, &[KITCHEN])]);

        run.accept(2);
        run.event(2, added(KITCHEN, "late"));
        assert_eq!(run.did(), []);
        run.accept(8);
        assert_eq!(run.events(), ready);
        run.event(8, added(KITCHEN, "on"));
        assert_eq!(run.events(), [first(0, &[state(KITCHEN, "on")], &[])]);
        assert_eq!(sent_within(&mut run, 600), Vec::<Value>::new());
    }
}

#[test]
fn a_silent_home_assistant_is_asked_once_a_minute() {
    let mut run = asked(only(&[KITCHEN]));
    let sent = sent_within(&mut run, 600);
    let subscriptions = sent.iter().filter(|m| m["type"] == "subscribe_entities");
    assert_eq!(subscriptions.count(), 10);
    assert_eq!(sent.len(), 20);
}

#[test]
fn a_set_that_waits_for_the_answer_is_sent_after_a_minute_without_one() {
    let mut run = asked(only(&[KITCHEN]));
    set(&mut run, only(&[LAMP]));
    let sent = sent_within(&mut run, 60);
    assert_eq!(sent, [unsubscribe(7, 2), subscribe(8, &[LAMP])]);

    // Without a used entity, the connection has nothing to wait for any more.
    let mut run = asked(only(&[KITCHEN]));
    set(&mut run, only(&[]));
    run.wait(secs(60));
    assert_eq!(run.events(), [READY, first(1, &[], &[])]);
}

#[test]
fn the_list_of_all_states_leaves_the_subscription_as_it_is() {
    let mut run = following(only(&[KITCHEN]));
    let entity_ids = Vec::new();
    run.command(Command::GetStates {
        key: KEY,
        entity_ids,
    });
    assert_eq!(run.sent()[1], json!({"id": 5, "type": "get_states"}));
    let listed = json!([{"entity_id": LAMP, "state": "on", "attributes": {}}]);
    run.text(json!({"id": 5, "type": "result", "success": true, "result": listed}));
    run.event(2, changed(KITCHEN, "on"));
    let states = vec![state(LAMP, "on")];
    let expected = [Event::States { key: KEY, states }, reported(KITCHEN, "on")];
    assert_eq!(run.events(), expected);
}
