// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Which entities of Home Assistant a Remote is offered, and what it is told about them.

mod common;

use std::time::Duration;

use common::{Driver, QUIET, SWITCH, available, available_ids, command, event, states, subscribe};
use fake_ha::{Answer, FakeHa};
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

/// The host name of the simulated Remote.
const NAME: &str = "test-remote";
const STATES: &str = "unfoldedcircle/entities/states";

/// Waits for this message about an entity, and passes over those about others.
async fn message(remote: &mut TestRemote, msg: &str, entity_id: &str) -> Value {
    let what = format!("{msg} of {entity_id}");
    let matches = |m: &Value| m["msg"] == msg && m["msg_data"]["entity_id"] == entity_id;
    let message = remote.expect(&what, matches).await;
    message.expect("the message")["msg_data"].clone()
}

/// Waits until the Remote is told that the switch is on.
async fn switched_on(remote: &mut TestRemote) {
    let matches =
        |m: &Value| m["msg"] == "entity_change" && m["msg_data"]["attributes"]["state"] == "ON";
    remote
        .expect("the state ON", matches)
        .await
        .expect("a change");
}

/// The entities named in the last request for states to the component, and the name of the Remote.
fn asked(ha: &FakeHa) -> (Value, Value) {
    let requests = ha.messages(STATES);
    let data = &requests.last().expect("a request")["data"];
    (data["entity_ids"].clone(), data["client_id"].clone())
}

#[tokio::test]
async fn the_entities_of_the_supported_domains_are_offered() {
    let ha = FakeHa::start().await;
    let named = json!({"friendly_name": "Küche Decke", "device_class": "outlet"});
    ha.set_state("switch.kitchen", "on", named);
    for id in [
        "input_boolean.guest_mode",
        "button.chime",
        "input_button.reset",
        "script.movie",
        "scene.night",
    ] {
        ha.set_state(id, "off", json!({}));
    }
    ha.set_state("switch.broken", "neither", json!({}));
    ha.set_state("switch.gone", "unavailable", json!({}));
    ha.set_state("vacuum.robot", "docked", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;

    let entities = available(&mut remote).await;
    let types = entities.iter().map(|entity| {
        let text = |name: &str| entity[name].as_str().expect("a text").to_owned();
        (text("entity_id"), text("entity_type"))
    });
    let expected = [
        ("button.chime", "button"),
        ("input_boolean.guest_mode", "switch"),
        ("input_button.reset", "button"),
        ("scene.night", "button"),
        ("script.movie", "button"),
        ("switch.gone", "switch"),
        ("switch.kitchen", "switch"),
    ];
    let expected = expected.map(|(id, kind)| (id.to_owned(), kind.to_owned()));
    assert_eq!(types.collect::<Vec<_>>(), expected);
    let kitchen = entities.last().expect("an entity");
    assert_eq!(kitchen["name"], json!({"en": "Küche Decke"}));
    assert_eq!(kitchen["device_class"], "outlet");
    assert_eq!(kitchen["features"], json!(["toggle"]));
    assert_eq!(kitchen.get("area"), None);
}

#[tokio::test]
async fn home_assistant_without_an_entity_to_offer_gives_an_empty_list() {
    let ha = FakeHa::start().await;
    ha.set_state("vacuum.robot", "docked", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(available(&mut remote).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_change_goes_to_the_remote_that_subscribed() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state("switch.other", "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    assert_eq!(states(&mut remote).await, [(SWITCH.into(), "OFF".into())]);

    ha.set_state("switch.other", "on", json!({}));
    // Only something the Remote does not see, then a state that cannot be converted.
    ha.set_state(SWITCH, "off", json!({"power": 5}));
    ha.set_state(SWITCH, "neither", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    let change = message(&mut remote, "entity_change", SWITCH).await;
    assert_eq!(change["attributes"], json!({"state": "ON"}));
    // Without the component the states are read once.
    assert_eq!(ha.messages("get_states").len(), 1);
}

#[tokio::test]
async fn an_entity_that_is_new_renamed_or_removed_is_told_at_once() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({"friendly_name": "Lamp"}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    message(&mut remote, "entity_available", SWITCH).await;
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);

    ha.set_state("scene.night", "unknown", json!({}));
    message(&mut remote, "entity_available", "scene.night").await;

    ha.set_state(SWITCH, "off", json!({"friendly_name": "Desk"}));
    let renamed = message(&mut remote, "entity_available", SWITCH).await;
    assert_eq!(renamed["name"], json!({"en": "Desk"}));

    ha.remove_state(SWITCH);
    message(&mut remote, "entity_removed", SWITCH).await;
    assert_eq!(available_ids(&mut remote).await, ["scene.night"]);

    // It works again when it comes back.
    ha.set_state(SWITCH, "on", json!({}));
    message(&mut remote, "entity_available", SWITCH).await;
    let answer = remote.request("entity_command", command("switch", SWITCH, "off"));
    assert_eq!(answer.await.expect("an answer")["code"], 200);
    ha.expect_message("call_service").await;
}

#[tokio::test]
async fn what_changed_during_a_standby_is_there_after_the_wake_up() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state("scene.old", "unknown", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(SWITCH, "on", json!({}));
    ha.remove_state("scene.old");
    event(&mut remote, "exit_standby").await;
    // The answer waits for the new list.
    assert_eq!(states(&mut remote).await, [(SWITCH.into(), "ON".into())]);
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
}

#[tokio::test]
async fn after_a_wake_up_the_answer_waits_for_a_slow_home_assistant() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(SWITCH, "on", json!({}));

    ha.hold("get_states");
    event(&mut remote, "exit_standby").await;
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    ha.expect_message("get_states").await;
    ha.expect_message("get_states").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    ha.release("get_states");
    let answer = remote.expect_response(request).await.expect("an answer");
    assert_eq!(
        answer["msg_data"][0]["attributes"]["state"], "ON",
        "{answer}"
    );
}

#[tokio::test]
async fn after_a_broken_connection_the_answer_waits_for_a_slow_home_assistant() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    ha.expect_message("get_states").await;

    ha.hold("get_states");
    ha.drop_connections();
    ha.set_state(SWITCH, "on", json!({}));
    ha.expect_message("get_states").await;
    driver.usable().await;
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    tokio::time::sleep(Duration::from_millis(200)).await;
    ha.release("get_states");
    let answer = remote.expect_response(request).await.expect("an answer");
    assert_eq!(
        answer["msg_data"][0]["attributes"]["state"], "ON",
        "{answer}"
    );
}

#[tokio::test]
async fn a_button_reports_its_availability_and_no_press() {
    let ha = FakeHa::start().await;
    ha.set_state("button.chime", "unknown", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &["button.chime"]).await;

    ha.set_state("button.chime", "2026-12-24T08:00:00+00:00", json!({}));
    ha.set_state("button.chime", "unavailable", json!({}));
    // The press before would be the first change.
    let change = remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    assert_eq!(
        change["msg_data"]["attributes"],
        json!({"state": "UNAVAILABLE"})
    );
}

#[tokio::test]
async fn the_entities_stay_known_without_home_assistant() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    ha.refuse_connections(true);
    ha.drop_connections();
    let unavailable = |m: &Value| m["msg_data"]["attributes"]["state"] == "UNAVAILABLE";
    remote
        .expect("the state UNAVAILABLE", unavailable)
        .await
        .expect("a change");
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
    assert_eq!(
        states(&mut remote).await,
        [(SWITCH.into(), "UNAVAILABLE".into())]
    );
}

#[tokio::test]
async fn the_answer_waits_until_home_assistant_has_sent_the_states() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.hold("get_states");
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    ha.expect_message("get_states").await;
    // The request was built before this change, and the simulation answers it afterwards.
    ha.set_state(SWITCH, "on", json!({}));
    tokio::time::sleep(Duration::from_millis(200)).await;
    ha.release("get_states");
    let answer = remote.expect_response(request).await.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    subscribe(&mut remote, &[SWITCH]).await;
    assert_eq!(states(&mut remote).await, [(SWITCH.into(), "ON".into())]);
}

#[tokio::test]
async fn the_commands_call_the_services_of_home_assistant() {
    let ha = FakeHa::start().await;
    ha.set_state("input_boolean.guest", "off", json!({}));
    for id in ["button.chime", "script.movie_time", "scene.night"] {
        ha.set_state(id, "unknown", json!({}));
    }
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    for (kind, id, cmd, service) in [
        ("switch", "input_boolean.guest", "on", "turn_on"),
        ("switch", "input_boolean.guest", "off", "turn_off"),
        ("switch", "input_boolean.guest", "toggle", "toggle"),
        ("button", "button.chime", "push", "press"),
        ("button", "script.movie_time", "push", "movie_time"),
        ("button", "scene.night", "push", "turn_on"),
    ] {
        let answer = remote
            .request("entity_command", command(kind, id, cmd))
            .await;
        assert_eq!(answer.expect("an answer")["code"], 200, "{id} {cmd}");
        let mut call = ha.expect_message("call_service").await;
        call.as_object_mut().expect("an object").remove("id");
        let domain = id.split_once('.').expect("a domain").0;
        let expected = json!({
            "type": "call_service", "domain": domain, "service": service, "target": {"entity_id": id},
        });
        assert_eq!(call, expected);
    }
    for (kind, id, cmd) in [
        ("switch", "input_boolean.guest", "dim"),
        ("button", "scene.night", "PUSH"),
    ] {
        let answer = remote
            .request("entity_command", command(kind, id, cmd))
            .await;
        assert_eq!(answer.expect("an answer")["code"], 501);
    }
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("call_service").len(), 6);
}

#[tokio::test]
async fn a_refused_request_for_the_states_ends_the_connection_and_is_tried_again() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.answer_once("get_states", Answer::error("unknown_error", "no"));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    ha.expect_client().await;
    ha.expect_client().await;
    // After a failed attempt, a request is not kept waiting for the next one.
    driver.usable().await;
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
}

#[tokio::test]
async fn the_component_is_told_the_remote_and_what_it_uses() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state("switch.other", "off", json!({}));
    ha.add_remote(NAME, &[]);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    // Nothing is used yet: the component gives every entity.
    assert_eq!(available_ids(&mut remote).await, [SWITCH, "switch.other"]);
    assert_eq!(asked(&ha), (json!([]), json!(NAME)));
    // The list was not read for an unknown Remote before.
    let names = ha.messages(STATES);
    assert!(
        names.iter().all(|m| m["data"]["client_id"] == NAME),
        "{names:?}"
    );

    subscribe(&mut remote, &[SWITCH]).await;
    ha.expect("the subscription", |entry| {
        let message = entry.message("unfoldedcircle/event/entities/subscribe");
        message.is_some_and(|m| m["data"] == json!({"entities": [SWITCH], "client_id": NAME}))
    })
    .await;
    // The component does not report what nobody uses, so the states are read for each request.
    assert_eq!(states(&mut remote).await, [(SWITCH.into(), "OFF".into())]);
    assert_eq!(asked(&ha), (json!([SWITCH]), json!(NAME)));
    ha.set_state(SWITCH, "on", json!({}));
    switched_on(&mut remote).await;
}

#[tokio::test]
async fn an_entity_that_is_not_used_stays_offered_while_the_user_chooses() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state("switch.other", "off", json!({}));
    ha.add_remote(NAME, &[]);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;

    // Its state is old, and is read as soon as the Remote uses it.
    ha.set_state("switch.other", "on", json!({}));
    subscribe(&mut remote, &["switch.other"]).await;
    let expected = [(SWITCH, "OFF"), ("switch.other", "ON")];
    let expected = expected.map(|(id, state)| (id.to_owned(), state.to_owned()));
    assert_eq!(states(&mut remote).await, expected);
}

#[tokio::test]
async fn the_entities_chosen_in_home_assistant_are_offered_with_the_next_request() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state("switch.other", "off", json!({}));
    ha.add_remote(NAME, &[SWITCH]);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    // What the Remote uses and what was chosen.
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);

    ha.choose_entities(NAME, &[SWITCH, "switch.other"]);
    message(&mut remote, "entity_available", "switch.other").await;
    let before = ha.messages(STATES).len();
    assert_eq!(available_ids(&mut remote).await, [SWITCH, "switch.other"]);
    assert_eq!(ha.messages(STATES).len(), before, "it was not read again");
    available_ids(&mut remote).await;
    assert_eq!(ha.messages(STATES).len(), before + 1);
}

#[tokio::test]
async fn a_component_that_is_found_later_gives_the_list_from_then_on() {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[SWITCH]).await;
    available(&mut remote).await;

    ha.add_remote(NAME, &[SWITCH]);
    ha.set_component(true);
    ha.load_component("unfoldedcircle");
    ha.expect_message(STATES).await;
    ha.set_state(SWITCH, "on", json!({}));
    switched_on(&mut remote).await;
}
