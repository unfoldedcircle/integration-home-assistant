// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The entities the Remotes use, on a Home Assistant without the component: which of them are
//! followed and read, and what each Remote gets.

mod common;

use std::time::Duration;

use common::{
    Driver, QUIET, SWITCH, available_ids, event, handled, heard, heard_before, message, refused,
    states, subscribe, subscribe_to_all, subscription, switch_on,
};
use fake_ha::{Activity, FakeHa, Pipeline, RegistryEntry};
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

const OTHER: &str = "switch.other";
const NEW: &str = "switch.new";
const LIST: &str = "config/entity_registry/list_for_display";

/// Home Assistant with these switches, which are off.
async fn home_assistant(switches: &[&str]) -> FakeHa {
    let ha = FakeHa::start().await;
    for id in switches {
        ha.set_state(id, "off", json!({}));
    }
    ha
}

/// A Remote that knows the entities of Home Assistant and uses these. What it was told so far is
/// read.
async fn using(driver: &Driver, entities: &[&str]) -> TestRemote {
    let mut remote = driver.remote().await;
    available_ids(&mut remote).await;
    subscribe(&mut remote, entities).await;
    assert_eq!(states(&mut remote).await.len(), entities.len());
    heard(&mut remote, QUIET).await;
    remote
}

fn with_states(entities: &[(&str, &str)]) -> Vec<(String, String)> {
    let entities = entities.iter();
    entities
        .map(|&(id, state)| (id.to_owned(), state.to_owned()))
        .collect()
}

/// The driver sends nothing more to Home Assistant for what has happened so far: a command comes
/// next, and until then there were only so many subscriptions.
async fn subscriptions_before_a_command(ha: &FakeHa, remote: &mut TestRemote) -> usize {
    let answer = remote.request("entity_command", switch_on()).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    ha.expect_message("call_service").await;
    ha.messages("subscribe_entities").len()
}

// A wake-up

#[tokio::test]
async fn a_wake_up_reads_only_the_used_entities_of_a_large_installation() {
    let names: Vec<String> = (0..2000).map(|i| format!("switch.n{i:04}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let ha = home_assistant(&names).await;
    let driver = Driver::start(&ha).await;
    // It is told every entity.
    let remote = TestRemote::builder(driver.address).timeout(Duration::from_secs(10));
    let mut remote = remote.connect().await.expect("the Remote connects");
    event(&mut remote, "connect").await;
    assert_eq!(available_ids(&mut remote).await, names);
    let used: Vec<&str> = names.iter().step_by(100).copied().collect();
    assert_eq!(used.len(), 20);
    subscribe(&mut remote, &used).await;
    assert_eq!(states(&mut remote).await.len(), 20);

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    for name in &names {
        ha.set_state(name, "on", json!({}));
    }
    let before = ha.record().len();
    ha.skip_record();
    event(&mut remote, "exit_standby").await;
    let current: Vec<_> = used.iter().map(|id| (*id, "ON")).collect();
    assert_eq!(states(&mut remote).await, with_states(&current));

    // The display information is read in the background. Nothing follows it.
    ha.expect_message("frontend/get_translations").await;
    tokio::time::sleep(QUIET).await;
    let record = ha.record().split_off(before);
    let sent = |kind: &str| -> Vec<Value> {
        let sent = record.iter().filter_map(|entry| entry.message(kind));
        sent.cloned().collect()
    };
    assert_eq!(sent("get_states"), [Value::Null; 0]);
    let followed = sent("subscribe_entities");
    assert_eq!(followed.len(), 1);
    assert_eq!(followed[0]["entity_ids"], json!(used));
}

#[tokio::test]
async fn a_connection_that_is_made_again_tells_nothing_of_an_entity_that_is_not_used() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let mut remote = using(&driver, &[SWITCH]).await;
    ha.refuse_connections(true);
    ha.drop_connections();
    refused(&ha).await;
    ha.refuse_connections(false);
    let back = heard_before(&mut remote, "entity_change switch.desk_lamp OFF").await;
    assert_eq!(back, ["entity_change switch.desk_lamp UNAVAILABLE"]);
    ha.expect_message("subscribe_entities").await;
    // The answer waits for the first states of this connection.
    states(&mut remote).await;
    ha.set_state(SWITCH, "on", json!({}));
    let told = heard_before(&mut remote, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, [""; 0]);
}

/// Home Assistant does not have every entity yet when it has just started.
#[tokio::test]
async fn used_entities_that_home_assistant_gets_while_it_starts_come_back_one_by_one() {
    let all = [SWITCH, NEW, OTHER];
    let ha = home_assistant(&all).await;
    let driver = Driver::start(&ha).await;
    let mut remote = using(&driver, &all).await;

    ha.refuse_connections(true);
    ha.close_connections(1000);
    ha.expect_end().await;
    for id in [NEW, OTHER] {
        ha.remove_state(id);
    }
    let subscriptions = ha.messages("subscribe_entities").len();
    ha.refuse_connections(false);
    for id in [NEW, OTHER] {
        message(&mut remote, "entity_removed", id).await;
    }
    assert_eq!(states(&mut remote).await, with_states(&[(SWITCH, "OFF")]));

    ha.set_state(OTHER, "on", json!({}));
    message(&mut remote, "entity_available", OTHER).await;
    let two = with_states(&[(SWITCH, "OFF"), (OTHER, "ON")]);
    assert_eq!(states(&mut remote).await, two);
    ha.set_state(NEW, "unavailable", json!({}));
    message(&mut remote, "entity_available", NEW).await;
    ha.set_state(NEW, "on", json!({}));
    let on = |m: &Value| {
        let data = &m["msg_data"];
        m["msg"] == "entity_change"
            && data["entity_id"] == NEW
            && data["attributes"]["state"] == "ON"
    };
    remote.expect("the state ON", on).await.expect("a change");
    let three = with_states(&[(SWITCH, "OFF"), (NEW, "ON"), (OTHER, "ON")]);
    assert_eq!(states(&mut remote).await, three);
    // All of it came with the one subscription of the connection.
    let sent = subscriptions_before_a_command(&ha, &mut remote).await;
    assert_eq!(sent, subscriptions + 1);
    assert_eq!(ha.messages("get_states").len(), 1);
}

/// The driver has just started, and the Remote subscribes while the first connection is made.
#[tokio::test]
async fn a_request_that_waits_while_the_driver_connects_has_the_entities_subscribed_meanwhile() {
    let ha = home_assistant(&[SWITCH]).await;
    // The first states, of no entity so far, wait for the display list.
    ha.hold(LIST);
    ha.hold("subscribe_entities");
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    ha.expect_message(LIST).await;
    subscribe(&mut remote, &[SWITCH]).await;
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    handled(&mut remote).await;
    ha.expect_message("subscribe_entities").await;
    ha.release(LIST);
    ha.expect_message("frontend/get_translations").await;
    tokio::time::sleep(QUIET).await;
    ha.release("subscribe_entities");
    let answer = remote.expect_response(request).await.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list");
    assert_eq!(states.len(), 1, "{answer}");
    assert_eq!(states[0]["entity_id"], SWITCH);
}

// The available entities

#[tokio::test]
async fn a_request_for_the_available_entities_while_the_driver_connects_has_all_of_them() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let mut remote = using(&driver, &[SWITCH]).await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(NEW, "off", json!({}));
    ha.remove_state(OTHER);

    ha.skip_record();
    ha.hold("auth");
    event(&mut remote, "exit_standby").await;
    let opened = |entry: &fake_ha::Entry| entry.activity == Activity::Opened;
    ha.expect("an attempt", opened).await;
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    handled(&mut remote).await;
    ha.release("auth");
    let answer = remote.expect_response(request).await.expect("an answer");
    let mut ids: Vec<_> = answer["msg_data"]["available_entities"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|entity| entity["entity_id"].as_str().expect("an identifier"))
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [SWITCH, NEW], "{answer}");
    assert_eq!(ha.messages("get_states").len(), 2);
}

#[tokio::test]
async fn an_unused_entity_that_is_gone_is_told_with_the_next_list() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let mut remote = using(&driver, &[SWITCH]).await;
    ha.remove_state(OTHER);
    // The driver is not told, and so is the Remote.
    ha.set_state(SWITCH, "on", json!({}));
    let told = heard_before(&mut remote, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, [""; 0]);

    assert_eq!(available_ids(&mut remote).await, [SWITCH]);
    message(&mut remote, "entity_removed", OTHER).await;
}

#[tokio::test]
async fn an_entity_that_is_used_without_being_offered_before_comes_with_its_state() {
    let ha = home_assistant(&[SWITCH]).await;
    let driver = Driver::start(&ha).await;
    let mut remote = using(&driver, &[SWITCH]).await;
    // Another Remote was offered it, for example.
    ha.set_state(NEW, "on", json!({"friendly_name": "Hallway"}));
    subscribe(&mut remote, &[NEW]).await;
    let told = message(&mut remote, "entity_available", NEW).await;
    assert_eq!(told["name"], json!({"en": "Hallway"}));
    let both = with_states(&[(SWITCH, "OFF"), (NEW, "ON")]);
    assert_eq!(states(&mut remote).await, both);
    assert_eq!(ha.messages("get_states").len(), 1);
}

// Several Remotes

/// Two Remotes, of which the first uses the one switch and the second the other.
async fn two_remotes(ha: &FakeHa, driver: &Driver) -> (TestRemote, TestRemote) {
    let a = using(driver, &[SWITCH]).await;
    subscription(ha, &[SWITCH]).await;
    let b = using(driver, &[OTHER]).await;
    (a, b)
}

#[tokio::test]
async fn the_entities_of_a_remote_that_leaves_are_not_followed_any_more() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let (mut a, mut b) = two_remotes(&ha, &driver).await;
    let both = subscription(&ha, &[SWITCH, OTHER]).await;
    // Each gets what it uses.
    ha.set_state(OTHER, "on", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    let told = heard_before(&mut a, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, [""; 0]);
    let told = heard_before(&mut b, "entity_change switch.other ON").await;
    assert_eq!(told, [""; 0]);

    ha.skip_record();
    b.close().await;
    let ended = ha.expect_message("unsubscribe_events").await;
    assert_eq!(ended["subscription"], both["id"]);
    subscription(&ha, &[SWITCH]).await;
    ha.set_state(SWITCH, "off", json!({}));
    let told = heard_before(&mut a, "entity_change switch.desk_lamp OFF").await;
    assert_eq!(told, [""; 0]);
    // What nobody uses any more stays offered.
    assert_eq!(available_ids(&mut a).await, [SWITCH, OTHER]);
}

#[tokio::test]
async fn the_entities_of_a_remote_in_standby_stay_current_while_another_one_is_awake() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let (mut a, mut b) = two_remotes(&ha, &driver).await;
    subscription(&ha, &[SWITCH, OTHER]).await;
    let subscriptions = ha.messages("subscribe_entities").len();

    // A request would end the standby.
    event(&mut b, "enter_standby").await;
    assert_eq!(heard(&mut b, QUIET).await, [""; 0]);
    ha.set_state(OTHER, "on", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    let told = heard_before(&mut a, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, [""; 0]);
    assert_eq!(heard(&mut b, QUIET).await, [""; 0]);
    event(&mut b, "exit_standby").await;
    assert_eq!(states(&mut b).await, with_states(&[(OTHER, "ON")]));
    let sent = subscriptions_before_a_command(&ha, &mut a).await;
    assert_eq!(sent, subscriptions);
}

// A Remote that is subscribed to all entities

#[tokio::test]
async fn a_remote_that_is_subscribed_to_all_gets_everything_with_one_subscription() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    subscribe_to_all(&mut remote).await;
    let two = with_states(&[(SWITCH, "OFF"), (OTHER, "OFF")]);
    assert_eq!(states(&mut remote).await, two);
    heard(&mut remote, QUIET).await;

    // Everything is told at once.
    ha.set_state(OTHER, "on", json!({}));
    let told = heard_before(&mut remote, "entity_change switch.other ON").await;
    assert_eq!(told, [""; 0]);
    ha.set_state(NEW, "off", json!({}));
    message(&mut remote, "entity_available", NEW).await;
    ha.remove_state(SWITCH);
    message(&mut remote, "entity_removed", SWITCH).await;

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.remove_state(OTHER);
    ha.set_state(NEW, "on", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    let subscriptions = ha.messages("subscribe_entities").len();
    event(&mut remote, "exit_standby").await;
    let two = with_states(&[(SWITCH, "ON"), (NEW, "ON")]);
    assert_eq!(states(&mut remote).await, two);
    message(&mut remote, "entity_removed", OTHER).await;
    message(&mut remote, "entity_available", SWITCH).await;
    let sent = subscriptions_before_a_command(&ha, &mut remote).await;
    assert_eq!(sent, subscriptions + 1);
    let followed = ha.messages("subscribe_entities");
    assert!(followed.iter().all(|m| m.get("entity_ids").is_none()));
    // The first event of the subscription has them all.
    assert_eq!(ha.messages("get_states"), [Value::Null; 0]);
    assert_eq!(available_ids(&mut remote).await, [SWITCH, NEW]);
    assert_eq!(ha.messages("get_states").len(), 1);
}

#[tokio::test]
async fn next_to_a_remote_subscribed_to_all_another_one_keeps_what_it_uses() {
    let ha = home_assistant(&[SWITCH, OTHER]).await;
    let driver = Driver::start(&ha).await;
    let mut a = using(&driver, &[SWITCH]).await;
    let first = subscription(&ha, &[SWITCH]).await;
    let mut b = driver.remote().await;
    subscribe_to_all(&mut b).await;
    let ended = ha.expect_message("unsubscribe_events").await;
    assert_eq!(ended["subscription"], first["id"]);
    let all = ha.expect_message("subscribe_entities").await;
    assert_eq!(all.get("entity_ids"), None);
    let two = with_states(&[(SWITCH, "OFF"), (OTHER, "OFF")]);
    assert_eq!(states(&mut b).await, two);
    heard(&mut b, QUIET).await;

    ha.set_state(OTHER, "on", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    let told = heard_before(&mut b, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, ["entity_change switch.other ON"]);
    let told = heard_before(&mut a, "entity_change switch.desk_lamp ON").await;
    assert_eq!(told, [""; 0]);

    // The set of the first one counts again.
    b.close().await;
    let ended = ha.expect_message("unsubscribe_events").await;
    assert_eq!(ended["subscription"], all["id"]);
    subscription(&ha, &[SWITCH]).await;
    ha.set_state(SWITCH, "off", json!({}));
    let told = heard_before(&mut a, "entity_change switch.desk_lamp OFF").await;
    assert_eq!(told, [""; 0]);
}

// Another Home Assistant

/// A sensor without a unit, whose value is a number only with a precision.
const PLAIN: &str = "sensor.plain";

#[tokio::test]
async fn nothing_of_the_home_assistant_of_before_is_used_with_another_address() {
    let (old, new) = (home_assistant(&[SWITCH]).await, home_assistant(&[]).await);
    old.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    old.register(&RegistryEntry::new(PLAIN, "test").precision(1));
    for ha in [&old, &new] {
        ha.set_state(PLAIN, "1.50", json!({}));
    }
    let driver = Driver::start(&old).await;
    let mut remote = using(&driver, &["assist", PLAIN, SWITCH]).await;
    event(&mut remote, "enter_standby").await;
    old.expect_end().await;

    driver.tokens.provide_address(&new.url());
    new.hold(LIST);
    event(&mut remote, "exit_standby").await;
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    subscription(&new, &[PLAIN, SWITCH]).await;
    new.expect_message(LIST).await;
    handled(&mut remote).await;
    new.release(LIST);
    // Without the precision, the voice assistant and the switch, which only the old one has.
    let answer = remote.expect_response(request).await.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list");
    assert_eq!(states.len(), 1, "{answer}");
    assert_eq!(states[0]["entity_id"], PLAIN);
    assert_eq!(states[0]["attributes"]["value"], "1.50");
    for id in ["assist", SWITCH] {
        message(&mut remote, "entity_removed", id).await;
    }
    assert_eq!(new.messages("get_states"), [Value::Null; 0]);
}
