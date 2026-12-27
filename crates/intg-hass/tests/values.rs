// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Sensors and numbers: how Home Assistant displays them, and the values a command sets.

mod common;

use std::time::Duration;

use common::{
    Driver, QUIET, available, change_language, event, heard, named_remote, subscribe, tell_in,
};
use fake_ha::{Activity, Answer, Entry, FakeHa, RegistryEntry};
use serde_json::{Value, json};
use tokio::time::Instant;
use ucr_integration_testing::TestRemote;

const LIST: &str = "config/entity_registry/list_for_display";
const TEXTS: &str = "frontend/get_translations";
const PRINTER: &str = "sensor.printer";
const ENERGY: &str = "sensor.energy";
const VOLUME: &str = "number.volume";
const IDLE: &str = "component.sensor.entity_component.enum.state.idle";

/// Home Assistant with a sensor that has a precision and one that has texts.
async fn home_assistant() -> FakeHa {
    let ha = FakeHa::start().await;
    let energy = json!({"device_class": "energy", "unit_of_measurement": "kWh"});
    ha.set_state(ENERGY, "12.0", energy);
    ha.register(&RegistryEntry::new(ENERGY, "meter").precision(2));
    ha.set_state(PRINTER, "idle", json!({"device_class": "enum"}));
    ha.register(&RegistryEntry::new(PRINTER, "ipp").translation_key("status"));
    ha.translate("de", IDLE, "Leerlauf");
    ha.translate("fr", IDLE, "Inactif");
    ha.translate(
        "de",
        "component.ipp.entity.sensor.status.state.printing",
        "Druckt",
    );
    ha.translate(
        "fr",
        "component.ipp.entity.sensor.status.state.printing",
        "Imprime",
    );
    ha
}

/// The options of an entity in the next answer with the available entities.
async fn options(remote: &mut TestRemote, id: &str) -> Value {
    let entities = available(remote).await;
    let entity = entities.iter().find(|entity| entity["entity_id"] == id);
    entity.expect("the entity")["options"].clone()
}

/// The value of an entity in the entity states.
async fn value(remote: &mut TestRemote, id: &str) -> Value {
    let answer = remote.request("get_entity_states", None).await;
    let answer = answer.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list");
    let entity = states.iter().find(|entity| entity["entity_id"] == id);
    entity.expect("the entity")["attributes"]["value"].clone()
}

/// The attributes of the next change.
async fn change(remote: &mut TestRemote) -> Value {
    let change = remote.expect_event("entity_change").await;
    change.expect("a change")["msg_data"]["attributes"].clone()
}

/// The languages the texts were asked in.
fn languages(ha: &FakeHa) -> Vec<Value> {
    let requests = ha.messages(TEXTS).into_iter();
    let mut languages: Vec<_> = requests
        .map(|request| request["language"].clone())
        .collect();
    languages.dedup();
    languages
}

/// The position of each message of these types, in the order Home Assistant got them.
fn order(ha: &FakeHa, kinds: &[&'static str]) -> Vec<&'static str> {
    let kind = |entry: &Entry| {
        kinds
            .iter()
            .find(|kind| entry.message(kind).is_some())
            .copied()
    };
    ha.record().iter().filter_map(kind).collect()
}

#[tokio::test]
async fn sensors_are_shown_as_in_home_assistant() {
    let ha = home_assistant().await;
    ha.set_state("binary_sensor.door", "on", json!({"device_class": "door"}));
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    tell_in(&mut remote, "remote-a", "de_CH").await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));
    subscribe(&mut remote, &[ENERGY, PRINTER, "binary_sensor.door"]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");
    assert_eq!(value(&mut remote, ENERGY).await, json!(12.0));
    assert_eq!(value(&mut remote, "binary_sensor.door").await, "on");

    ha.set_state(PRINTER, "printing", json!({"device_class": "enum"}));
    assert_eq!(change(&mut remote).await, json!({"value": "Druckt"}));
    ha.set_state(ENERGY, "unavailable", json!({"device_class": "energy"}));
    let gone = json!({"state": "UNAVAILABLE", "value": null});
    assert_eq!(change(&mut remote).await, gone);

    let command = json!({"entity_type": "sensor", "entity_id": ENERGY, "cmd_id": "on"});
    let answer = remote.request("entity_command", Some(command)).await;
    assert_eq!(answer.expect("an answer")["code"], 501);
    assert_eq!(ha.messages("call_service").len(), 0);
}

#[tokio::test]
async fn the_display_list_is_read_before_the_states_and_for_each_request() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));
    // Once for the connection and this request, which waited for it.
    assert_eq!(order(&ha, &[LIST, "get_states"]), [LIST, "get_states"]);
    // An entity no Remote uses is not reported: all states are read for each of these requests.
    available(&mut remote).await;
    let both = [LIST, "get_states"];
    assert_eq!(order(&ha, &both), [LIST, "get_states", LIST, "get_states"]);

    // A precision alone makes a sensor numeric, so its value changes as well.
    ha.set_state("sensor.plain", "1.50", json!({}));
    subscribe(&mut remote, &["sensor.plain"]).await;
    assert_eq!(value(&mut remote, "sensor.plain").await, "1.50");
    ha.register(&RegistryEntry::new("sensor.plain", "test").precision(1));
    // The entity states do not wait for the display list, and do not read it.
    assert_eq!(value(&mut remote, "sensor.plain").await, "1.50");
    assert_eq!(order(&ha, &both).len(), 4);
    assert_eq!(
        options(&mut remote, "sensor.plain").await,
        json!({"decimals": 1})
    );
    assert_eq!(value(&mut remote, "sensor.plain").await, json!(1.5));
    assert_eq!(order(&ha, &both).len(), 6);
}

#[tokio::test]
async fn a_new_language_is_used_for_the_values_that_follow() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    tell_in(&mut remote, "remote-a", "de_DE").await;
    available(&mut remote).await;
    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;
    ha.skip_record();

    change_language(&mut remote, "fr_FR").await;
    ha.expect("the texts in French", |entry| {
        let request = entry.message(TEXTS);
        request.is_some_and(|m| m["language"] == "fr" && m["category"] == "entity_component")
    })
    .await;
    // Nothing is reported because of the language.
    assert_eq!(heard(&mut remote, QUIET).await, [""; 0]);
    ha.set_state(PRINTER, "printing", json!({"device_class": "enum"}));
    assert_eq!(change(&mut remote).await, json!({"value": "Imprime"}));
    ha.set_state(PRINTER, "idle", json!({"device_class": "enum"}));
    assert_eq!(change(&mut remote).await, json!({"value": "Inactif"}));

    // A request makes the others follow, too.
    change_language(&mut remote, "de_DE").await;
    ha.expect("the texts in German", |entry| {
        entry.message(TEXTS).is_some_and(|m| m["language"] == "de")
    })
    .await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");
}

#[tokio::test]
async fn the_first_list_has_the_language_the_remote_tells_meanwhile() {
    let ha = home_assistant().await;
    ha.hold("get_states");
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    // All states are read for a request for the available entities.
    let asked = remote.send_request("get_available_entities", None).await;
    asked.expect("sent");
    ha.expect_message("get_states").await;
    assert_eq!(languages(&ha), ["en"]);
    tell_in(&mut remote, "remote-a", "de_DE").await;
    ha.expect_message("get_states").await;
    ha.release("get_states");
    assert_eq!(languages(&ha), ["en", "de"]);
    available(&mut remote).await;
    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");
}

#[tokio::test]
async fn a_language_told_while_the_list_is_read_is_the_one_of_the_texts() {
    let ha = home_assistant().await;
    ha.hold(LIST);
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    ha.expect_message(LIST).await;
    tell_in(&mut remote, "remote-a", "de_DE").await;
    ha.expect_message(LIST).await;
    ha.release(LIST);
    available(&mut remote).await;
    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");

    // An answer without a language changes nothing.
    change_language(&mut remote, "").await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(value(&mut remote, PRINTER).await, "Leerlauf");
    assert_eq!(languages(&ha), ["de"]);
}

#[tokio::test]
async fn without_texts_the_precision_is_used() {
    let ha = home_assistant().await;
    ha.answer_always(TEXTS, Answer::error("unknown_error", "no texts"));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));
    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "idle");
}

#[tokio::test]
async fn without_the_display_list_the_states_are_read_all_the_same() {
    let ha = home_assistant().await;
    ha.answer_always(LIST, Answer::error("unknown_command", "Unknown command."));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(options(&mut remote, ENERGY).await, Value::Null);
    assert_eq!(ha.messages(TEXTS).len(), 0);
}

/// A Remote that waits for an answer longer than the driver takes.
async fn patient_remote(driver: &Driver) -> TestRemote {
    let remote = TestRemote::builder(driver.address).timeout(Duration::from_secs(10));
    let mut remote = remote.connect().await.expect("a connection");
    event(&mut remote, "connect").await;
    remote
}

/// Whether a request was answered when the limit for the display information had passed, and before
/// the SDK stops waiting.
fn after_the_limit(asked: Instant) -> bool {
    let time = asked.elapsed();
    (Duration::from_millis(2500)..Duration::from_millis(4500)).contains(&time)
}

#[tokio::test]
async fn without_the_display_list_and_the_pipelines_a_remote_gets_the_states_in_time() {
    let ha = home_assistant().await;
    ha.answer_always(LIST, Answer::Silence);
    ha.answer_always("assist_pipeline/pipeline/list", Answer::Silence);
    let driver = Driver::start(&ha).await;
    let mut remote = patient_remote(&driver).await;
    let asked = Instant::now();
    assert_eq!(available(&mut remote).await.len(), 2);
    assert!(after_the_limit(asked));

    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "idle");
    // Only the request reads this change.
    ha.set_state(PRINTER, "", json!({"device_class": "enum"}));
    tokio::time::sleep(QUIET).await;
    // The states do not wait for the display list.
    let asked = Instant::now();
    assert_eq!(value(&mut remote, PRINTER).await, "");
    assert!(asked.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn the_list_and_the_texts_have_one_limit_together() {
    let ha = home_assistant().await;
    ha.hold(LIST);
    ha.answer_always(TEXTS, Answer::Silence);
    let driver = Driver::start(&ha).await;
    let mut remote = patient_remote(&driver).await;
    let asked = Instant::now();
    let release = async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        ha.release(LIST);
    };
    let (options, ()) = tokio::join!(options(&mut remote, ENERGY), release);
    assert_eq!(options, json!({"decimals": 2}));
    assert!(after_the_limit(asked));
}

#[tokio::test]
async fn the_language_is_the_one_of_the_remote_that_is_named() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut a = named_remote(&driver, None).await;
    tell_in(&mut a, "remote-a", "de_DE").await;
    available(&mut a).await;
    let mut b = named_remote(&driver, None).await;
    tell_in(&mut b, "remote-b", "fr_FR").await;
    available(&mut b).await;
    assert_eq!(languages(&ha).last(), Some(&json!("fr")));

    event(&mut b, "enter_standby").await;
    available(&mut a).await;
    assert_eq!(languages(&ha).last(), Some(&json!("de")));
}

#[tokio::test]
async fn the_display_information_stays_over_a_standby_and_until_other_settings() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));
    ha.answer_always(LIST, Answer::error("unknown_error", "not now"));
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));

    ha.skip_record();
    ha.drop_connections();
    ha.expect_client().await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));

    event(&mut remote, "enter_standby").await;
    ha.expect("the end", |entry| {
        matches!(entry.activity, Activity::Ended(_))
    })
    .await;
    event(&mut remote, "exit_standby").await;
    ha.expect_client().await;
    assert_eq!(options(&mut remote, ENERGY).await, json!({"decimals": 2}));

    // Other settings can be those of another Home Assistant.
    let settings = driver.home_assistant.settings();
    let changed = driver.home_assistant.change(settings).await;
    changed.expect("stored");
    ha.expect_client().await;
    // The answer is on its way to the driver.
    let gone = async { while options(&mut remote, ENERGY).await != Value::Null {} };
    let gone = tokio::time::timeout(Duration::from_secs(5), gone).await;
    gone.expect("no precision any more");
}

/// A sensor without a unit, whose value is a number only with a precision.
const PLAIN: &str = "sensor.plain";

#[tokio::test]
async fn first_states_that_wait_for_the_display_list_are_given_with_what_changed_meanwhile() {
    let ha = home_assistant().await;
    ha.set_state(PLAIN, "1.50", json!({}));
    ha.register(&RegistryEntry::new(PLAIN, "test").precision(1));
    ha.hold(LIST);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[PLAIN, ENERGY]).await;
    let request = remote.send_request("get_entity_states", None).await;
    let request = request.expect("sent");
    ha.expect_message(LIST).await;
    ha.expect_message("subscribe_entities").await;
    // Home Assistant has sent the first states, which wait. Then one changes, and one is removed.
    ha.set_state(PLAIN, "2.50", json!({}));
    ha.remove_state(ENERGY);
    tokio::time::sleep(Duration::from_millis(200)).await;
    ha.release(LIST);
    let answer = remote.expect_response(request).await.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list");
    assert_eq!(states.len(), 1, "{answer}");
    assert_eq!(states[0]["attributes"]["value"], json!(2.5), "{answer}");
    assert_eq!(ha.messages(LIST).len(), 1);
}

#[tokio::test]
async fn after_a_wake_up_the_states_do_not_wait_for_the_display_list_which_is_read_once() {
    let ha = home_assistant().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[PRINTER]).await;
    assert_eq!(value(&mut remote, PRINTER).await, "idle");
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(PRINTER, "printing", json!({"device_class": "enum"}));

    ha.hold(LIST);
    ha.skip_record();
    let both = [LIST, "get_states"];
    let before = order(&ha, &both).len();
    event(&mut remote, "exit_standby").await;
    assert_eq!(value(&mut remote, PRINTER).await, "printing");
    // It is read again in the background, for the connection.
    ha.expect_message(LIST).await;

    // A request for the available entities takes the reading that is on its way.
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(order(&ha, &both)[before..], [LIST]);
    ha.release(LIST);
    let answer = remote.expect_response(request).await.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    assert_eq!(order(&ha, &both)[before..], [LIST, "get_states"]);
}

#[tokio::test]
async fn a_precision_that_changed_during_a_standby_is_told_once_the_display_list_is_read() {
    let ha = home_assistant().await;
    ha.set_state(PLAIN, "1.50", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[PLAIN]).await;
    assert_eq!(value(&mut remote, PLAIN).await, "1.50");
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.register(&RegistryEntry::new(PLAIN, "test").precision(1));

    ha.hold(LIST);
    let subscriptions = ha.messages("subscribe_entities").len();
    event(&mut remote, "exit_standby").await;
    // With what was read on the connection before.
    assert_eq!(value(&mut remote, PLAIN).await, "1.50");
    ha.release(LIST);
    let told = remote.expect_event("entity_available").await;
    let told = told.expect("the definition");
    assert_eq!(told["msg_data"]["entity_id"], PLAIN);
    assert_eq!(told["msg_data"]["options"], json!({"decimals": 1}));
    assert_eq!(value(&mut remote, PLAIN).await, json!(1.5));
    // The subscription of the connection, and once more for the display list that is not the same.
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("subscribe_entities").len(), subscriptions + 2);
    assert_eq!(ha.messages("get_states").len(), 1);
}

#[tokio::test]
async fn a_text_that_is_cleared_is_told_with_the_next_request() {
    let ha = FakeHa::start().await;
    let message = "sensor.message";
    ha.set_state(message, "Parcel", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[message]).await;
    assert_eq!(value(&mut remote, message).await, "Parcel");
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;
    let states = ha.messages("get_states").len();
    let subscriptions = ha.messages("subscribe_entities").len();
    ha.set_state(message, "", json!({}));
    assert_eq!(heard(&mut remote, QUIET).await, [""; 0]);
    assert_eq!(value(&mut remote, message).await, "");
    assert_eq!(value(&mut remote, message).await, "");
    // The subscription is sent again once, and has the states of now.
    assert_eq!(ha.messages("subscribe_entities").len(), subscriptions + 1);
    assert_eq!(ha.messages("get_states").len(), states);
}

async fn send(remote: &mut TestRemote, id: &str, cmd: &str, params: Value) -> Value {
    let data = json!({"entity_type": "number", "entity_id": id, "cmd_id": cmd, "params": params});
    let answer = remote.request("entity_command", Some(data)).await;
    answer.expect("an answer")["code"].clone()
}

/// The service of the next call, and the value it sets.
async fn called(ha: &FakeHa) -> (Value, Value) {
    let call = ha.expect_message("call_service").await;
    (
        call["service"].clone(),
        call["service_data"]["value"].clone(),
    )
}

fn set(value: impl Into<Value>) -> (Value, Value) {
    (json!("set_value"), value.into())
}

/// A volume from 0 to 100.
fn volume(ha: &FakeHa, state: &str) {
    ha.set_state(VOLUME, state, json!({"min": 0, "max": 100, "step": 1}));
}

#[tokio::test]
async fn the_commands_of_numbers_call_their_services() {
    let ha = FakeHa::start().await;
    volume(&ha, "50.0");
    let half = json!({"min": 0, "max": 10, "step": 0.5});
    ha.set_state("input_number.bass", "2.0", half);
    ha.set_state("counter.cups", "4", json!({"step": 2}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    let types = available(&mut remote).await;
    assert!(types.iter().all(|entity| entity["entity_type"] == "number"));
    let service = |name: &str| (json!(name), Value::Null);
    for (id, cmd, params, expected) in [
        (
            VOLUME,
            "set_value",
            json!({"value": 42.4, "duration": 500}),
            Ok(set(42)),
        ),
        (VOLUME, "increment", json!({"step": 10}), Ok(set(52))),
        (VOLUME, "decrement", json!({}), Ok(set(51))),
        (
            "input_number.bass",
            "set_value",
            json!({"value": 3.6}),
            Ok(set(3.5)),
        ),
        (
            "input_number.bass",
            "increment",
            json!({}),
            Ok(service("increment")),
        ),
        (
            "input_number.bass",
            "decrement",
            json!({"step": 2}),
            Ok(set(2)),
        ),
        (
            "counter.cups",
            "decrement",
            json!({}),
            Ok(service("decrement")),
        ),
        ("counter.cups", "set_value", json!({"value": 7}), Ok(set(8))),
        (VOLUME, "increment", json!({"step": 0}), Err(400)),
        (VOLUME, "increment", json!({"step": -1}), Err(400)),
        (VOLUME, "increment", json!({"step": "1"}), Err(400)),
        (VOLUME, "set_value", json!({}), Err(400)),
        (VOLUME, "set_value", json!({"value": "42"}), Err(400)),
        (VOLUME, "reset", json!({}), Err(501)),
        ("number.none", "increment", json!({}), Err(404)),
    ] {
        let code = send(&mut remote, id, cmd, params.clone()).await;
        match expected {
            Ok(expected) => {
                assert_eq!(code, 200, "{id} {cmd} {params}");
                assert_eq!(called(&ha).await, expected, "{id} {cmd} {params}");
            }
            Err(expected) => assert_eq!(code, expected, "{id} {cmd} {params}"),
        }
    }
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("call_service").len(), 8);
}

#[tokio::test]
async fn steps_in_quick_succession_build_on_each_other() {
    let ha = FakeHa::start().await;
    volume(&ha, "50");
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[VOLUME]).await;
    for expected in [51, 52] {
        assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 200);
        assert_eq!(called(&ha).await, set(expected));
    }
    // The report of the first command does not undo the second.
    volume(&ha, "51");
    assert_eq!(change(&mut remote).await, json!({"value": 51.0}));
    assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 200);
    assert_eq!(called(&ha).await, set(53));
    // Once it is reported, the next value of Home Assistant counts.
    volume(&ha, "53");
    volume(&ha, "20");
    assert_eq!(change(&mut remote).await, json!({"value": 53.0}));
    assert_eq!(change(&mut remote).await, json!({"value": 20.0}));
    assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 200);
    assert_eq!(called(&ha).await, set(21));
}

#[tokio::test]
async fn a_command_that_cannot_be_sent_changes_no_expected_value() {
    let ha = FakeHa::start().await;
    volume(&ha, "50");
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    ha.refuse_connections(true);
    ha.drop_connections();
    let refused = async {
        while driver.home_assistant.client().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let refused = tokio::time::timeout(Duration::from_secs(5), refused).await;
    refused.expect("the connection is gone");
    assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 503);
    ha.refuse_connections(false);
    driver.usable().await;
    assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 200);
    assert_eq!(called(&ha).await, set(51));
}

#[tokio::test]
async fn a_number_without_a_value_takes_no_step() {
    let ha = FakeHa::start().await;
    volume(&ha, "unavailable");
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[VOLUME]).await;
    assert_eq!(value(&mut remote, VOLUME).await, Value::Null);
    assert_eq!(send(&mut remote, VOLUME, "increment", json!({})).await, 503);
    let half = json!({"value": 50});
    assert_eq!(send(&mut remote, VOLUME, "set_value", half).await, 200);
    assert_eq!(called(&ha).await, set(50));
}

#[tokio::test]
async fn a_new_range_is_told_and_used_at_once() {
    let ha = FakeHa::start().await;
    volume(&ha, "50");
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, Some("remote-a")).await;
    available(&mut remote).await;
    // Home Assistant reports the changes of an entity a Remote uses.
    subscribe(&mut remote, &[VOLUME]).await;
    // What it was told about the first list.
    heard(&mut remote, QUIET).await;
    ha.set_state(VOLUME, "50", json!({"min": 0, "max": 200, "step": 1}));
    let told = remote.expect_event("entity_available").await;
    assert!(told.expect("the definition").to_string().contains("200"));
    let high = json!({"value": 150});
    assert_eq!(send(&mut remote, VOLUME, "set_value", high).await, 200);
    assert_eq!(called(&ha).await, set(150));
}
