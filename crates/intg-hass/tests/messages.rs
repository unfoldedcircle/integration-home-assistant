// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Everything the driver sends to a Home Assistant with the component, in its order.
//!
//! The component keeps what it is told about a Remote. These sequences are those of the driver before
//! it followed the used entities itself, and none of that may change them.

mod common;

use std::time::Duration;

use common::{
    Driver, INFO, QUIET, SWITCH, available, change_language, event, handled, heard, heard_before,
    named_remote, states, subscribe, subscribe_to_all, switch_on, tell, unsubscribe,
};
use fake_ha::{Activity, End, Entry, FakeHa, RegistryEntry};
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

const NAME: &str = "test-remote";
const OTHER: &str = "switch.other";
const PRINTER: &str = "sensor.printer";
const LIST: &str = "config/entity_registry/list_for_display";
const CHOICE: &str = "unfoldedcircle/event/configure";
const CHANGES: &str = "unfoldedcircle/event/entities";

/// Compares what Home Assistant got, one step after the other.
struct Messages<'a> {
    ha: &'a FakeHa,
    /// How many entries of the record were compared.
    compared: usize,
}

impl<'a> Messages<'a> {
    fn of(ha: &'a FakeHa) -> Self {
        Self { ha, compared: 0 }
    }

    /// Waits for as many messages as are expected, which have to be the next ones. One more is seen
    /// by the next step.
    async fn next(&mut self, expected: &[Vec<String>]) {
        let expected = expected.concat();
        let enough = async {
            while self.ha.record().len() < self.compared + expected.len() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        // What is missing is seen below.
        let _ = tokio::time::timeout(Duration::from_secs(5), enough).await;
        let lines = lines(&self.ha.record());
        assert_eq!(lines[self.compared..], expected);
        self.compared = lines.len();
    }

    /// Passes over what Home Assistant got so far.
    fn skip(&mut self) {
        self.compared = self.ha.record().len();
    }

    /// Nothing more comes.
    async fn end(mut self) {
        tokio::time::sleep(QUIET).await;
        self.next(&[]).await;
    }
}

/// Each entry as a line: the type of a message and its content without the `id`. A subscription that
/// is ended is named by its type, and how many of this type there were on the connection.
fn lines(record: &[Entry]) -> Vec<String> {
    let line = |(position, entry): (usize, &Entry)| match &entry.activity {
        Activity::Message(message) => {
            let before = &record[..position];
            let mut content = message.clone();
            for place in ["/subscription", "/data/subscription_id"] {
                if let Some(id) = content.pointer_mut(place) {
                    *id = subscription(before, entry.connection, id).into();
                }
            }
            if let Some(version) = content.pointer_mut("/data/version") {
                assert_eq!(*version, intg_hass::APP_VERSION);
                *version = "VERSION".into();
            }
            let content = content.as_object_mut().expect("an object");
            content.remove("id");
            let kind = content.remove("type").expect("a type");
            let kind = kind.as_str().expect("a text");
            if content.is_empty() {
                kind.to_owned()
            } else {
                format!("{kind} {}", json!(content))
            }
        }
        Activity::Ended(End::ByClient(Some(1000))) => "closed".to_owned(),
        Activity::Opened => "opened".to_owned(),
        Activity::Authenticated => "authenticated".to_owned(),
        Activity::Ended(End::Dropped) => "dropped".to_owned(),
        other => panic!("not expected: {other:?}"),
    };
    record.iter().enumerate().map(line).collect()
}

fn subscription(before: &[Entry], connection: usize, id: &Value) -> String {
    let messages = before.iter().filter(|entry| entry.connection == connection);
    let messages = messages.filter_map(|entry| match &entry.activity {
        Activity::Message(message) => Some(message),
        _ => None,
    });
    let messages: Vec<&Value> = messages.collect();
    let own = messages.iter().position(|message| message["id"] == *id);
    let own = own.expect("the message that subscribed");
    let kind = &messages[own]["type"];
    let same = messages[..=own].iter().filter(|m| m["type"] == *kind);
    format!("{} {}", kind.as_str().expect("a text"), same.count())
}

fn line(text: &str) -> Vec<String> {
    vec![text.to_owned()]
}

fn opened() -> Vec<String> {
    ["opened", "authenticated", INFO].map(str::to_owned).into()
}

/// The first subscriptions with the component: the choice of the user, and the used entities.
fn subscribed(name: &str, used: &[&str]) -> Vec<String> {
    let choice = json!({"data": {"client_id": name, "version": "VERSION"}});
    let changes = json!({"data": {"client_id": name, "entities": used}});
    vec![
        format!("{CHOICE}/subscribe {choice}"),
        format!("{CHANGES}/subscribe {changes}"),
    ]
}

/// The subscription to the choice of the user is made again, in the place of the one with this
/// number.
fn choice_again(name: &str, number: usize) -> Vec<String> {
    again(CHOICE, name, number, &subscribed(name, &[])[0])
}

/// The subscription to the used entities is made again, in the place of the one with this number.
fn changes_again(name: &str, number: usize, used: &[&str]) -> Vec<String> {
    again(CHANGES, name, number, &subscribed(name, used)[1])
}

fn again(kind: &str, name: &str, number: usize, subscribe: &str) -> Vec<String> {
    let ended = format!("{kind}/subscribe {number}");
    let ended = json!({"data": {"client_id": name, "subscription_id": ended}});
    vec![format!("{kind}/unsubscribe {ended}"), subscribe.to_owned()]
}

/// What the entities are converted with.
fn display_in(language: &str) -> Vec<String> {
    let texts = |category: &str, integration: &str| {
        let content =
            json!({"category": category, "integration": [integration], "language": language});
        format!("frontend/get_translations {content}")
    };
    vec![
        LIST.to_owned(),
        "assist_pipeline/pipeline/list".to_owned(),
        texts("entity", "ipp"),
        texts("entity_component", "sensor"),
    ]
}

fn states_of(name: &str, entities: &[&str]) -> Vec<String> {
    let content = json!({"data": {"client_id": name, "entity_ids": entities}});
    line(&format!("unfoldedcircle/entities/states {content}"))
}

/// The states are read, with what they are converted with.
fn read(name: &str, entities: &[&str]) -> Vec<String> {
    [display_in("en"), states_of(name, entities)].concat()
}

/// The media players that are followed with Home Assistant itself.
fn follow(players: &[&str]) -> Vec<String> {
    let content = json!({"entity_ids": players});
    line(&format!("subscribe_entities {content}"))
}

fn unfollow(subscription: &str) -> Vec<String> {
    let content = json!({"subscription": subscription});
    line(&format!("unsubscribe_events {content}"))
}

fn switched_on() -> Vec<String> {
    let content =
        json!({"domain": "switch", "service": "turn_on", "target": {"entity_id": SWITCH}});
    line(&format!("call_service {content}"))
}

/// Home Assistant with the component, two switches, a sensor with texts, and this Remote.
async fn home_assistant() -> FakeHa {
    let ha = FakeHa::builder().component().start().await;
    entities(&ha);
    ha
}

fn entities(ha: &FakeHa) {
    ha.set_state(SWITCH, "off", json!({}));
    ha.set_state(OTHER, "off", json!({}));
    ha.set_state(PRINTER, "idle", json!({"device_class": "enum"}));
    ha.register(&RegistryEntry::new(PRINTER, "ipp").translation_key("status"));
    ha.add_remote(NAME, &[]);
}

/// A Remote whose name the driver knows before Home Assistant has answered whether it has the
/// component.
async fn known_remote(ha: &FakeHa, driver: &Driver) -> TestRemote {
    ha.hold(INFO);
    let mut remote = driver.remote().await;
    ha.expect_message(INFO).await;
    handled(&mut remote).await;
    ha.release(INFO);
    remote
}

async fn switch(remote: &mut TestRemote) {
    let answer = remote.request("entity_command", switch_on());
    assert_eq!(answer.await.expect("an answer")["code"], 200);
}

#[tokio::test]
async fn a_remote_that_connects_uses_entities_sleeps_and_wakes_up() {
    let ha = home_assistant().await;
    let (more, used) = (["assist", SWITCH, OTHER], ["assist", SWITCH]);
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    available(&mut remote).await;
    messages.next(&[read(NAME, &[])]).await;
    subscribe(&mut remote, &[SWITCH]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[SWITCH]),
            read(NAME, &[SWITCH]),
        ])
        .await;
    states(&mut remote).await;
    messages.next(&[read(NAME, &[SWITCH])]).await;
    subscribe(&mut remote, &["assist", OTHER]).await;
    messages
        .next(&[
            choice_again(NAME, 2),
            changes_again(NAME, 2, &more),
            read(NAME, &more),
        ])
        .await;
    unsubscribe(&mut remote, &[OTHER]).await;
    messages
        .next(&[choice_again(NAME, 3), changes_again(NAME, 3, &used)])
        .await;
    // Nothing is new.
    subscribe(&mut remote, &[SWITCH]).await;
    // The changes are sent to the Remote, and nothing is asked for.
    ha.set_state(SWITCH, "", json!({}));
    ha.set_state(SWITCH, "on", json!({}));
    remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    switch(&mut remote).await;
    messages.next(&[switched_on()]).await;
    available(&mut remote).await;
    messages.next(&[read(NAME, &used)]).await;

    event(&mut remote, "enter_standby").await;
    messages.next(&[line("closed")]).await;
    event(&mut remote, "exit_standby").await;
    messages
        .next(&[opened(), subscribed(NAME, &used), read(NAME, &used)])
        .await;
    states(&mut remote).await;
    messages.next(&[read(NAME, &used)]).await;
    ha.drop_connections();
    messages
        .next(&[
            line("dropped"),
            opened(),
            subscribed(NAME, &used),
            read(NAME, &used),
        ])
        .await;
    messages.end().await;
}

#[tokio::test]
async fn a_second_remote_that_sleeps_and_leaves() {
    const B: &str = "remote-b";
    let both = [SWITCH, OTHER];
    let ha = home_assistant().await;
    ha.add_remote(B, &[]);
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut a = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    subscribe(&mut a, &[SWITCH]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[SWITCH]),
            read(NAME, &[SWITCH]),
        ])
        .await;

    let mut b = named_remote(&driver, Some(B)).await;
    messages.next(&[choice_again(B, 2), read(B, &[])]).await;
    available(&mut b).await;
    messages.next(&[read(B, &[])]).await;
    subscribe(&mut b, &[OTHER]).await;
    messages
        .next(&[
            choice_again(B, 3),
            changes_again(B, 2, &both),
            read(B, &both),
        ])
        .await;
    states(&mut a).await;
    messages.next(&[read(B, &both)]).await;
    event(&mut b, "enter_standby").await;
    messages
        .next(&[choice_again(NAME, 4), read(NAME, &both)])
        .await;
    b.close().await;
    messages
        .next(&[choice_again(NAME, 5), changes_again(NAME, 3, &[SWITCH])])
        .await;
    states(&mut a).await;
    messages.next(&[read(NAME, &[SWITCH])]).await;
    messages.end().await;
}

#[tokio::test]
async fn an_entity_that_is_used_while_the_whole_list_is_asked_for() {
    let ha = home_assistant().await;
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    let first = [opened(), subscribed(NAME, &[]), read(NAME, &[])];
    messages.next(&first).await;

    ha.hold(LIST);
    let request = remote.send_request("get_available_entities", None).await;
    let request = request.expect("sent");
    let (before, texts) = {
        let mut before = display_in("en");
        let texts = before.split_off(2);
        (before, texts)
    };
    messages.next(&[before]).await;
    subscribe(&mut remote, &[SWITCH]).await;
    let changed = [choice_again(NAME, 1), changes_again(NAME, 1, &[SWITCH])];
    messages.next(&changed).await;
    ha.release(LIST);
    // One answer is enough for both.
    messages.next(&[texts, states_of(NAME, &[SWITCH])]).await;
    let answer = remote.expect_response(request).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    messages.end().await;
}

#[tokio::test]
async fn a_remote_that_subscribes_to_all_entities() {
    let ha = home_assistant().await;
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    subscribe_to_all(&mut remote).await;
    states(&mut remote).await;
    messages.next(&[read(NAME, &[])]).await;
    event(&mut remote, "enter_standby").await;
    messages.next(&[line("closed")]).await;
    event(&mut remote, "exit_standby").await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    messages.end().await;
}

#[tokio::test]
async fn a_remote_that_tells_no_name_and_then_its_name_and_another_language() {
    let ha = home_assistant().await;
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = named_remote(&driver, None).await;
    messages.next(&[opened(), subscribed("", &[])]).await;
    tell(&mut remote, NAME).await;
    messages
        .next(&[choice_again(NAME, 1), read(NAME, &[])])
        .await;
    change_language(&mut remote, "de_DE").await;
    messages.next(&[display_in("de")]).await;
    messages.end().await;
}

#[tokio::test]
async fn entities_that_a_user_chooses() {
    let ha = home_assistant().await;
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    subscribe(&mut remote, &[SWITCH]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[SWITCH]),
            read(NAME, &[SWITCH]),
        ])
        .await;
    ha.choose_entities(NAME, &[SWITCH, OTHER]);
    let is_other =
        |m: &Value| m["msg"] == "entity_available" && m["msg_data"]["entity_id"] == OTHER;
    remote
        .expect("the chosen entity", is_other)
        .await
        .expect("told");
    // The first request is answered with what the component has sent.
    available(&mut remote).await;
    available(&mut remote).await;
    messages.next(&[read(NAME, &[SWITCH])]).await;
    messages.end().await;
}

#[tokio::test]
async fn a_media_player_whose_group_is_followed() {
    const A: &str = "media_player.a";
    const B: &str = "media_player.b";
    const C: &str = "media_player.c";
    let ha = home_assistant().await;
    for id in [A, B, C] {
        ha.register(&RegistryEntry::new(id, "music_assistant"));
        ha.set_state(
            id,
            "idle",
            json!({"supported_features": 524_288, "group_members": []}),
        );
    }
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    subscribe(&mut remote, &[A]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[A]),
            follow(&[B, C]),
            read(NAME, &[A]),
        ])
        .await;
    subscribe(&mut remote, &[B]).await;
    messages
        .next(&[
            choice_again(NAME, 2),
            changes_again(NAME, 2, &[A, B]),
            follow(&[C]),
            unfollow("subscribe_entities 1"),
            read(NAME, &[A, B]),
        ])
        .await;
    event(&mut remote, "enter_standby").await;
    messages.next(&[line("closed")]).await;
    event(&mut remote, "exit_standby").await;
    messages
        .next(&[
            opened(),
            subscribed(NAME, &[A, B]),
            read(NAME, &[A, B]),
            follow(&[C]),
        ])
        .await;
    unsubscribe(&mut remote, &[A, B]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[]),
            unfollow("subscribe_entities 1"),
        ])
        .await;
    messages.end().await;
}

#[tokio::test]
async fn a_component_that_is_found_later() {
    let ha = FakeHa::start().await;
    entities(&ha);
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[SWITCH]).await;
    // Without the component the sequence is not the one of before.
    available(&mut remote).await;
    ha.expect_message("get_states").await;
    messages.skip();

    ha.set_component(true);
    ha.load_component("unfoldedcircle");
    messages
        .next(&[
            line(INFO),
            unfollow("subscribe_entities 1"),
            unfollow("subscribe_events 1"),
            subscribed(NAME, &[SWITCH]),
            read(NAME, &[SWITCH]),
        ])
        .await;
    states(&mut remote).await;
    messages.next(&[read(NAME, &[SWITCH])]).await;
    // Every change comes once: the own subscription has ended.
    heard(&mut remote, QUIET).await;
    for state in ["on", "off"] {
        ha.set_state(SWITCH, state, json!({}));
    }
    let last = "entity_change switch.desk_lamp OFF";
    let before = heard_before(&mut remote, last).await;
    assert_eq!(before, ["entity_change switch.desk_lamp ON"]);
    messages.end().await;
}

#[tokio::test]
async fn a_command_before_the_answer_about_the_component() {
    let ha = home_assistant().await;
    let mut messages = Messages::of(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = known_remote(&ha, &driver).await;
    messages
        .next(&[opened(), subscribed(NAME, &[]), read(NAME, &[])])
        .await;
    subscribe(&mut remote, &[SWITCH]).await;
    messages
        .next(&[
            choice_again(NAME, 1),
            changes_again(NAME, 1, &[SWITCH]),
            read(NAME, &[SWITCH]),
        ])
        .await;
    event(&mut remote, "enter_standby").await;
    messages.next(&[line("closed")]).await;

    ha.hold(INFO);
    event(&mut remote, "exit_standby").await;
    switch(&mut remote).await;
    messages.next(&[opened(), switched_on()]).await;
    ha.release(INFO);
    messages
        .next(&[subscribed(NAME, &[SWITCH]), read(NAME, &[SWITCH])])
        .await;
    messages.end().await;
}
