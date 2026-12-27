// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities with the component of Home Assistant: it is told the Remote, and reports only the
//! entities a Remote uses.

mod common;

use std::time::Duration;

use common::{
    Driver, QUIET, SWITCH, available_ids, command, event, heard, heard_before, named_remote,
    states, subscribe, tell,
};
use fake_ha::{Answer, FakeHa};
use serde_json::{Value, json};
use tokio::time::Instant;

const NAME: &str = "remote-a";
const OTHER: &str = "switch.other";
const STATES: &str = "unfoldedcircle/entities/states";

/// Home Assistant with two switches that are off.
async fn home_assistant() -> FakeHa {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state(OTHER, "off", json!({}));
    ha
}

/// The entities and the name in each request for the states.
fn asked(ha: &FakeHa) -> Vec<(Value, Value)> {
    let requests = ha.messages(STATES).into_iter();
    let data = requests.map(|mut request| request["data"].take());
    data.map(|data| (data["entity_ids"].clone(), data["client_id"].clone()))
        .collect()
}

fn state(id: &str, state: &str) -> (String, String) {
    (id.to_owned(), state.to_owned())
}

#[tokio::test]
async fn the_first_request_waits_for_the_name_of_the_remote() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    driver.usable().await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(asked(&ha), []);
    tell(&mut remote, NAME).await;
    assert_eq!(available_ids(&mut remote).await, [SWITCH, OTHER]);
    let names = asked(&ha).into_iter().map(|(_, name)| name);
    assert!(names.into_iter().all(|name| name == NAME));
}

#[tokio::test]
async fn a_remote_that_tells_no_name_gets_the_entities_after_a_second() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    let started = Instant::now();
    assert_eq!(available_ids(&mut remote).await, [SWITCH, OTHER]);
    assert!(started.elapsed() > Duration::from_millis(900));
    assert_eq!(asked(&ha), [(json!([]), json!(""))]);

    // When it tells the name, the list is the one for that name.
    ha.add_remote(NAME, &[OTHER]);
    subscribe(&mut remote, &[SWITCH]).await;
    tell(&mut remote, NAME).await;
    ha.expect("a request with the name", |entry| {
        let request = entry.message(STATES);
        request.is_some_and(|m| m["data"]["client_id"] == NAME)
    })
    .await;
}

#[tokio::test]
async fn a_second_remote_takes_no_entity_from_the_first() {
    let ha = home_assistant().await;
    ha.add_remote("remote-a", &[SWITCH]);
    ha.add_remote("remote-b", &[]);
    let driver = Driver::start(&ha).await;
    let mut a = named_remote(&driver, Some("remote-a")).await;
    subscribe(&mut a, &[SWITCH]).await;
    states(&mut a).await;
    heard(&mut a, QUIET).await;

    // A new Remote uses nothing: it can choose from every entity.
    let mut b = named_remote(&driver, Some("remote-b")).await;
    assert_eq!(available_ids(&mut b).await, [SWITCH, OTHER]);
    subscribe(&mut b, &[OTHER]).await;
    available_ids(&mut b).await;
    assert_eq!(
        asked(&ha).last(),
        Some(&(json!([SWITCH, OTHER]), json!("remote-b")))
    );

    let messages = heard(&mut a, QUIET).await;
    assert!(!messages.iter().any(|m| m.contains(SWITCH)), "{messages:?}");
    assert_eq!(states(&mut a).await, [state(SWITCH, "OFF")]);
    let answer = a.request("entity_command", command("switch", SWITCH, "on"));
    assert_eq!(answer.await.expect("an answer")["code"], 200);
    // The changes of both arrive.
    heard(&mut b, QUIET).await;
    ha.set_state(SWITCH, "on", json!({}));
    ha.set_state(OTHER, "on", json!({}));
    assert_eq!(
        heard(&mut a, QUIET).await,
        ["entity_change switch.desk_lamp ON"]
    );
    assert_eq!(
        heard(&mut b, QUIET).await,
        ["entity_change switch.other ON"]
    );

    // The name is the one of a Remote that is awake.
    event(&mut b, "enter_standby").await;
    states(&mut a).await;
    let (_, name) = asked(&ha).pop().expect("a request");
    assert_eq!(name, "remote-a");
}

#[tokio::test]
async fn the_name_stays_known_when_the_remote_connects_again() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    drop(remote);
    ha.expect_end().await;
    let before = asked(&ha).len();
    let _remote = named_remote(&driver, None).await;
    driver.usable().await;
    tokio::time::sleep(QUIET).await;
    let requests = asked(&ha).split_off(before);
    assert!(!requests.is_empty());
    let named = requests.iter().all(|(_, name)| name == NAME);
    assert!(named, "{requests:?}");
}

#[tokio::test]
async fn a_request_without_an_answer_does_not_hold_up_the_next_one() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    tokio::time::sleep(QUIET).await;

    ha.answer_once(STATES, Answer::Silence);
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    tokio::time::sleep(Duration::from_millis(4500)).await;
    remote.expect_response(request).await.expect("an answer");
    let before = asked(&ha).len();
    let started = Instant::now();
    states(&mut remote).await;
    available_ids(&mut remote).await;
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(asked(&ha).len(), before + 2);
}

#[tokio::test]
async fn an_entity_that_is_used_from_now_on_gets_its_current_state() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    heard(&mut remote, QUIET).await;
    // Nobody uses it: the component does not report this.
    ha.set_state(OTHER, "on", json!({}));

    // A read is running that does not name the new entity.
    ha.hold(STATES);
    let first = remote.send_request("get_entity_states", None).await;
    let first = first.expect("sent");
    tokio::time::sleep(Duration::from_millis(100)).await;
    subscribe(&mut remote, &[OTHER]).await;
    let second = remote.send_request("get_entity_states", None).await;
    let second = second.expect("sent");
    tokio::time::sleep(Duration::from_millis(100)).await;
    ha.release(STATES);
    remote.expect_response(first).await.expect("an answer");
    let answer = remote.expect_response(second).await.expect("an answer");
    let entities = answer["msg_data"].as_array().expect("a list");
    let other = entities.iter().find(|entity| entity["entity_id"] == OTHER);
    assert_eq!(other.expect("the entity")["attributes"]["state"], "ON");
}

#[tokio::test]
async fn an_old_state_is_corrected_also_if_the_remote_does_not_ask() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    heard(&mut remote, QUIET).await;
    ha.set_state(OTHER, "on", json!({}));
    subscribe(&mut remote, &[OTHER]).await;
    let messages = heard(&mut remote, QUIET).await;
    let last = messages.last().map(String::as_str);
    assert_eq!(last, Some("entity_change switch.other ON"), "{messages:?}");
}

#[tokio::test]
async fn a_used_entity_that_changes_or_is_removed_is_told() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    heard(&mut remote, QUIET).await;
    ha.set_state(SWITCH, "on", json!({}));
    ha.remove_state(SWITCH);
    let told = heard_before(&mut remote, "entity_removed switch.desk_lamp null").await;
    assert_eq!(told, ["entity_change switch.desk_lamp ON"]);
    assert_eq!(states(&mut remote).await, []);
}

/// The subscription and the request arrive together, while the connection has much to do.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_request_after_a_subscription_names_the_new_entity() {
    let ha = home_assistant().await;
    let names: Vec<String> = (0..100).map(|i| format!("switch.n{i}")).collect();
    for name in &names {
        ha.set_state(name, "off", json!({}));
    }
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    for name in &names {
        for i in 0..20 {
            let state = if i % 2 == 0 { "on" } else { "off" };
            ha.set_state(SWITCH, state, json!({}));
        }
        let ids = json!({"entity_ids": [name]});
        let sent = remote.send_request("subscribe_events", Some(ids)).await;
        sent.expect("sent");
        states(&mut remote).await;
        let (last, _) = asked(&ha).pop().expect("a request");
        let last = last.as_array().expect("a list").clone();
        assert!(last.contains(&json!(name)), "{name}: {last:?}");
    }
}

#[tokio::test]
async fn a_request_for_the_states_takes_no_entity_back() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    let messages = heard(&mut remote, QUIET).await;
    let removed = messages.iter().any(|m| m.starts_with("entity_removed"));
    assert!(!removed, "{messages:?}");
    // The entities chosen in Home Assistant take none back either.
    ha.add_remote(NAME, &[SWITCH]);
    ha.choose_entities(NAME, &[SWITCH]);
    let messages = heard(&mut remote, QUIET).await;
    let removed = messages.iter().any(|m| m.starts_with("entity_removed"));
    assert!(!removed, "{messages:?}");
}

#[tokio::test]
async fn after_a_wake_up_the_states_are_current() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(SWITCH, "on", json!({}));
    let before = asked(&ha).len();
    event(&mut remote, "exit_standby").await;
    assert_eq!(states(&mut remote).await, [state(SWITCH, "ON")]);
    // What is known of the Remote is used from the first request on.
    assert_eq!(asked(&ha)[before], (json!([SWITCH]), json!(NAME)));
}

#[tokio::test]
async fn a_whole_list_that_is_read_again_for_a_new_entity_stays_a_whole_list() {
    let ha = home_assistant().await;
    ha.set_state("switch.old", "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some(NAME)).await;
    let all = available_ids(&mut remote).await;
    assert_eq!(all, [SWITCH, "switch.old", OTHER]);
    subscribe(&mut remote, &[SWITCH]).await;
    states(&mut remote).await;
    tokio::time::sleep(QUIET).await;

    // The component does not report that it is gone, since nobody uses it.
    ha.remove_state("switch.old");
    ha.hold(STATES);
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    tokio::time::sleep(Duration::from_millis(100)).await;
    subscribe(&mut remote, &[OTHER]).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    ha.release(STATES);
    let answer = remote.expect_response(request).await.expect("an answer");
    let entities = answer["msg_data"]["available_entities"].as_array();
    assert_eq!(entities.expect("a list").len(), 2, "{answer}");
}

/// The component is found while this request is not answered yet, and no Remote has told its name.
async fn found_during(request: &str) {
    let ha = FakeHa::start().await;
    ha.set_state(SWITCH, "off", json!({}));
    ha.hold(request);
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    if request == "get_states" {
        // Without the component, all states are read for a request for the available entities.
        let asked = remote.send_request("get_available_entities", None).await;
        asked.expect("sent");
    }
    ha.expect_message(request).await;
    ha.set_component(true);
    ha.load_component("unfoldedcircle");
    tokio::time::sleep(QUIET).await;
    ha.release(request);
    let quick = Instant::now();
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
    assert!(quick.elapsed() < Duration::from_secs(2), "{request}");
    // Asked once for the name that never came, and for the request.
    assert!(!asked(&ha).is_empty(), "{request}");
    let quick = Instant::now();
    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
    assert!(quick.elapsed() < Duration::from_secs(1), "{request}");
}

#[tokio::test]
async fn a_component_that_is_found_before_the_first_list_is_asked_without_a_name() {
    tokio::join!(
        found_during("get_states"),
        found_during("config/entity_registry/list_for_display")
    );
}
