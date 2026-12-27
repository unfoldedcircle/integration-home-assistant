// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Groups of media players: what a Remote is told about them, and what its commands call.

mod common;

use std::time::Duration;

use common::{Driver, QUIET, available, event, heard, message, subscribe, unsubscribe};
use fake_ha::{Answer, FakeHa, RegistryEntry};
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

const LIVING: &str = "media_player.living_room";
const KITCHEN: &str = "media_player.kitchen";
const BEDROOM: &str = "media_player.bedroom";
const ALL: [&str; 3] = [LIVING, KITCHEN, BEDROOM];
/// The name of the Remote in the tests.
const NAME: &str = "test-remote";
/// Volume set and mute, and grouping.
const FEATURES: u64 = 524_288 | 8 | 4;
/// The request for the entity registry.
const REGISTRY: &str = "config/entity_registry/list_for_display";

fn player(volume: f64) -> Value {
    json!({
        "supported_features": FEATURES, "group_members": [], "volume_level": volume,
        "is_volume_muted": false, "active_queue": null,
    })
}

/// Adds three players of Music Assistant: the living room plays.
fn add_players(ha: &FakeHa) {
    ha.simulate_players();
    for (id, name, volume) in [
        (LIVING, "Living room", 0.4),
        (KITCHEN, "Kitchen", 0.2),
        (BEDROOM, "Bedroom", 0.3),
    ] {
        ha.register(&RegistryEntry::new(id, "music_assistant"));
        let mut given = player(volume);
        given["friendly_name"] = name.into();
        if id == LIVING {
            given["active_queue"] = "living".into();
        }
        ha.set_state(id, if id == LIVING { "playing" } else { "idle" }, given);
    }
}

/// Home Assistant with the players, and a Remote that uses these.
async fn start(ha: &FakeHa, used: &[&str]) -> (Driver, TestRemote) {
    add_players(ha);
    let driver = Driver::start(ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, used).await;
    (driver, remote)
}

async fn send(remote: &mut TestRemote, id: &str, cmd_id: &str, params: Value) -> Value {
    let command =
        json!({"entity_type": "media_player", "entity_id": id, "cmd_id": cmd_id, "params": params});
    let answer = remote.request("entity_command", Some(command)).await;
    answer.expect("an answer")["code"].clone()
}

/// The attributes of a player in the entity states.
async fn attributes(remote: &mut TestRemote, id: &str) -> Value {
    let answer = remote.request("get_entity_states", None).await;
    let answer = answer.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list").iter();
    let mut found = states.filter(|state| state["entity_id"] == id);
    found.next().expect("the player")["attributes"].clone()
}

/// Waits until a player has this attribute: the states of Home Assistant come one after the other.
async fn until(remote: &mut TestRemote, id: &str, name: &str, expected: impl Fn(&Value) -> bool) {
    let mut last = Value::Null;
    for _ in 0..100 {
        last = attributes(remote, id).await[name].clone();
        if expected(&last) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{id} has the {name} {last}");
}

fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(|player| player["entity_id"].as_str())
        .collect()
}

async fn has_members(remote: &mut TestRemote, id: &str, members: &[&str]) {
    until(remote, id, "group_members", |list| ids(list) == members).await;
}

/// The calls so far, such as `join living_room`.
fn calls(ha: &FakeHa) -> Vec<String> {
    let calls = ha.messages("call_service").into_iter();
    calls
        .map(|call| {
            let id = call["target"]["entity_id"].as_str().expect("a player");
            let id = id.trim_start_matches("media_player.");
            format!("{} {id}", call["service"].as_str().expect("a service"))
        })
        .collect()
}

/// Waits for so many calls, and that there are no more.
async fn expect_calls(ha: &FakeHa, expected: &[&str]) {
    for _ in 0..100 {
        if calls(ha).len() >= expected.len() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut calls = calls(ha);
    let mut expected = expected.to_vec();
    // Those of a step are made at the same time.
    calls.sort();
    expected.sort_unstable();
    assert_eq!(calls, expected);
}

/// The volumes that were set, in the order of the calls to this player.
fn volumes(ha: &FakeHa, id: &str) -> Vec<f64> {
    let calls = ha.messages("call_service").into_iter();
    calls
        .filter(|call| call["service"] == "volume_set" && call["target"]["entity_id"] == id)
        .filter_map(|call| call["service_data"]["volume_level"].as_f64())
        .collect()
}

#[tokio::test]
async fn the_players_offer_groups_and_a_transfer() {
    let ha = FakeHa::start().await;
    add_players(&ha);
    let tv = "media_player.tv";
    ha.set_state(tv, "on", json!({"supported_features": 4}));
    ha.register(&RegistryEntry::new("media_player.sonos", "sonos"));
    ha.set_state("media_player.sonos", "idle", player(0.1));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    let players = available(&mut remote).await;
    let features = |id: &str| {
        let player = players.iter().find(|player| player["entity_id"] == id);
        let features = player.expect("the player")["features"].clone();
        let all = [
            "grouping",
            "group_volume",
            "group_mute",
            "transfer_playback",
        ];
        let has = |name: &&str| {
            features
                .as_array()
                .expect("a list")
                .iter()
                .any(|f| f == name)
        };
        all.into_iter().filter(has).collect::<Vec<_>>()
    };
    let all = [
        "grouping",
        "group_volume",
        "group_mute",
        "transfer_playback",
    ];
    assert_eq!(features(KITCHEN), all);
    assert_eq!(features("media_player.sonos"), ["grouping"]);
    assert!(features(tv).is_empty());

    subscribe(&mut remote, &[KITCHEN, tv, "media_player.sonos"]).await;
    let kitchen = attributes(&mut remote, KITCHEN).await;
    assert_eq!(kitchen["group_members"], json!([]));
    let candidates = json!([
        {"entity_id": BEDROOM, "name": "Bedroom"}, {"entity_id": LIVING, "name": "Living room"},
    ]);
    assert_eq!(kitchen["group_candidates"], candidates);
    assert_eq!(kitchen["group_volume"], 20);
    assert_eq!(kitchen["group_muted"], false);
    let living = json!([{"entity_id": LIVING, "name": "Living room"}]);
    assert_eq!(kitchen["transfer_sources"], living);
    let tv = attributes(&mut remote, tv).await;
    for name in [
        "group_members",
        "group_candidates",
        "group_volume",
        "transfer_sources",
    ] {
        assert_eq!(tv.get(name), None, "{name}");
    }
}

#[tokio::test]
async fn a_changed_group_is_told_for_every_member_and_nothing_else() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    let code = send(
        &mut remote,
        LIVING,
        "join",
        json!({"group_members": [KITCHEN]}),
    )
    .await;
    assert_eq!(code, 200);
    let mut told = Vec::new();
    while !(told.contains(&LIVING.to_owned()) && told.contains(&KITCHEN.to_owned())) {
        let change = remote
            .expect_event("entity_change")
            .await
            .expect("a change");
        let data = &change["msg_data"];
        if ids(&data["attributes"]["group_members"]) == [LIVING, KITCHEN] {
            told.push(
                data["entity_id"]
                    .as_str()
                    .expect("an identifier")
                    .to_owned(),
            );
        }
    }
    assert_eq!(attributes(&mut remote, KITCHEN).await["group_volume"], 40);

    // Another title concerns nobody but the player, and none of its group attributes.
    tokio::time::sleep(QUIET).await;
    attributes(&mut remote, KITCHEN).await;
    let mut given = player(0.4);
    given["group_members"] = json!([LIVING, KITCHEN]);
    given["friendly_name"] = "Living room".into();
    given["active_queue"] = "living".into();
    given["media_title"] = "So What".into();
    ha.set_state(LIVING, "playing", given);
    let change = remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    assert_eq!(change["msg_data"]["entity_id"], LIVING);
    let changed = change["msg_data"]["attributes"].as_object();
    let changed: Vec<_> = changed.expect("an object").keys().collect();
    assert!(
        changed.iter().any(|name| *name == "media_title"),
        "{changed:?}"
    );
    assert!(
        !changed.iter().any(|name| name.starts_with("group")),
        "{changed:?}"
    );
}

#[tokio::test]
async fn a_player_is_added_through_a_follower_and_removed() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    let add = |id: &str| json!({"group_members": [id]});
    assert_eq!(send(&mut remote, LIVING, "join", add(KITCHEN)).await, 200);
    has_members(&mut remote, KITCHEN, &[LIVING, KITCHEN]).await;
    assert_eq!(send(&mut remote, KITCHEN, "join", add(BEDROOM)).await, 200);
    has_members(&mut remote, BEDROOM, &ALL).await;
    expect_calls(&ha, &["join living_room", "join living_room"]).await;

    assert_eq!(send(&mut remote, LIVING, "unjoin", add(KITCHEN)).await, 200);
    has_members(&mut remote, KITCHEN, &[]).await;
    has_members(&mut remote, LIVING, &[LIVING, BEDROOM]).await;
    // It is in no group, and in none with the living room: nothing happens.
    assert_eq!(send(&mut remote, KITCHEN, "unjoin", json!({})).await, 200);
    assert_eq!(send(&mut remote, LIVING, "unjoin", add(KITCHEN)).await, 200);
    assert_eq!(calls(&ha).len(), 3);
    let unknown = add("media_player.gone");
    assert_eq!(send(&mut remote, LIVING, "join", unknown).await, 404);
}

#[tokio::test]
async fn an_exact_group_removes_players_after_the_others_were_added() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    send(
        &mut remote,
        LIVING,
        "join",
        json!({"group_members": [KITCHEN]}),
    )
    .await;
    has_members(&mut remote, LIVING, &[LIVING, KITCHEN]).await;

    ha.hold("call_service");
    let set = json!({"group_members": [BEDROOM]});
    // It is answered before Home Assistant has done anything.
    assert_eq!(send(&mut remote, LIVING, "set_group", set).await, 200);
    expect_calls(&ha, &["join living_room", "join living_room"]).await;
    ha.release("call_service");
    has_members(&mut remote, LIVING, &[LIVING, BEDROOM]).await;
    has_members(&mut remote, KITCHEN, &[]).await;
    assert_eq!(
        calls(&ha).last().map(String::as_str),
        Some("unjoin kitchen")
    );

    let alone = json!({"group_members": []});
    assert_eq!(send(&mut remote, LIVING, "set_group", alone).await, 200);
    has_members(&mut remote, BEDROOM, &[]).await;
    assert_eq!(
        calls(&ha).last().map(String::as_str),
        Some("unjoin bedroom")
    );
}

#[tokio::test]
async fn a_failed_call_does_not_stop_the_others() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    send(
        &mut remote,
        LIVING,
        "join",
        json!({"group_members": [KITCHEN]}),
    )
    .await;
    has_members(&mut remote, LIVING, &[LIVING, KITCHEN]).await;
    ha.answer_once("call_service", Answer::error("home_assistant_error", "no"));
    let set = json!({"group_members": [BEDROOM]});
    assert_eq!(send(&mut remote, LIVING, "set_group", set).await, 200);
    // The bedroom could not be added.
    has_members(&mut remote, LIVING, &[]).await;
}

#[tokio::test]
async fn groups_are_changed_one_command_after_the_other() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    ha.hold("call_service");
    let add = |id: &str| json!({"group_members": [id]});
    assert_eq!(send(&mut remote, LIVING, "join", add(KITCHEN)).await, 200);
    // The second is sent once the first is done.
    let second = json!({
        "entity_type": "media_player", "entity_id": BEDROOM, "cmd_id": "join",
        "params": add(KITCHEN),
    });
    let waits = remote.request("entity_command", Some(second));
    let early = tokio::time::timeout(QUIET, waits).await;
    assert!(early.is_err(), "{early:?}");
    assert_eq!(calls(&ha), ["join living_room"]);
    ha.release("call_service");
    expect_calls(&ha, &["join living_room", "join bedroom"]).await;
    has_members(&mut remote, KITCHEN, &[BEDROOM, KITCHEN]).await;
}

#[tokio::test]
async fn the_volume_of_the_group_keeps_the_balance() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    send(
        &mut remote,
        LIVING,
        "join",
        json!({"group_members": [KITCHEN]}),
    )
    .await;
    has_members(&mut remote, LIVING, &[LIVING, KITCHEN]).await;
    for level in [20, 0, 40] {
        let volume = json!({"volume": level});
        assert_eq!(
            send(&mut remote, KITCHEN, "group_volume", volume).await,
            200
        );
        until(&mut remote, LIVING, "group_volume", |now| *now == level).await;
    }
    assert_eq!(volumes(&ha, LIVING), [0.2, 0.0, 0.4]);
    assert_eq!(volumes(&ha, KITCHEN), [0.1, 0.0, 0.2]);
    assert!(volumes(&ha, BEDROOM).is_empty());

    assert_eq!(
        send(&mut remote, KITCHEN, "group_mute_toggle", json!({})).await,
        200
    );
    until(&mut remote, LIVING, "group_muted", |muted| *muted == true).await;
    // Its own volume is still its own.
    assert_eq!(
        send(&mut remote, KITCHEN, "volume", json!({"volume": 50})).await,
        200
    );
    until(&mut remote, LIVING, "group_volume", |now| *now == 50).await;
    assert_eq!(attributes(&mut remote, LIVING).await["volume"], 40);
}

#[tokio::test]
async fn a_held_volume_key_does_not_queue_calls() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    ha.hold("call_service");
    for _ in 0..10 {
        assert_eq!(
            send(&mut remote, LIVING, "group_volume_up", json!({})).await,
            200
        );
    }
    assert_eq!(volumes(&ha, LIVING), [0.43]);
    ha.release("call_service");
    until(&mut remote, LIVING, "group_volume", |now| *now == 70).await;
    assert_eq!(volumes(&ha, LIVING), [0.43, 0.7]);
}

#[tokio::test]
async fn a_playback_moves_to_the_player() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &ALL).await;
    assert_eq!(
        send(&mut remote, KITCHEN, "transfer_playback", json!({})).await,
        200
    );
    until(&mut remote, KITCHEN, "state", |state| state == "PLAYING").await;
    until(&mut remote, BEDROOM, "transfer_sources", |list| {
        ids(list) == [KITCHEN]
    })
    .await;
    let source = json!({"source": KITCHEN});
    assert_eq!(
        send(&mut remote, BEDROOM, "transfer_playback", source).await,
        200
    );
    until(&mut remote, BEDROOM, "state", |state| state == "PLAYING").await;
    let call = ha.messages("call_service").pop().expect("a call");
    assert_eq!(call["domain"], "music_assistant");
    assert_eq!(call["service_data"], json!({"source_player": KITCHEN}));
    // Nothing else plays now.
    assert_eq!(
        send(&mut remote, BEDROOM, "transfer_playback", json!({})).await,
        400
    );
    assert_eq!(calls(&ha).len(), 2);
}

async fn with_component(used: &[&str]) -> (FakeHa, Driver, TestRemote) {
    let ha = FakeHa::builder().component().start().await;
    add_players(&ha);
    ha.set_state("switch.other", "off", json!({}));
    ha.add_remote(NAME, used);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, used).await;
    (ha, driver, remote)
}

#[tokio::test]
async fn with_the_component_the_other_players_are_followed() {
    let (ha, _driver, mut remote) = with_component(&[LIVING]).await;
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([BEDROOM, KITCHEN]));
    let others = |list: &Value| ids(list) == [BEDROOM, KITCHEN];
    until(&mut remote, LIVING, "group_candidates", others).await;

    // A member that is not configured on the Remote counts, with its name and its volume.
    let add = json!({"group_members": [KITCHEN]});
    assert_eq!(send(&mut remote, LIVING, "join", add).await, 200);
    has_members(&mut remote, LIVING, &[LIVING, KITCHEN]).await;
    let living = attributes(&mut remote, LIVING).await;
    assert_eq!(living["group_members"][1]["name"], "Kitchen");
    let down = json!({"volume": 20});
    assert_eq!(send(&mut remote, LIVING, "group_volume", down).await, 200);
    until(&mut remote, LIVING, "group_volume", |now| *now == 20).await;
    assert_eq!(volumes(&ha, KITCHEN), [0.1]);
    let mut louder = player(0.6);
    louder["group_members"] = json!([LIVING, KITCHEN]);
    ha.set_state(KITCHEN, "playing", louder);
    until(&mut remote, LIVING, "group_volume", |now| *now == 60).await;

    // The user has chosen the living room only.
    assert_eq!(ha.chosen_entities(NAME), Some(vec![LIVING.to_owned()]));
    ha.remove_state(BEDROOM);
    let gone = |list: &Value| ids(list) == [KITCHEN];
    until(&mut remote, LIVING, "group_candidates", gone).await;
}

#[tokio::test]
async fn the_followed_players_change_with_those_the_remote_uses() {
    let (ha, _driver, mut remote) = with_component(&[LIVING]).await;
    ha.expect_message("subscribe_entities").await;
    let answer = remote.request("subscribe_events", Some(json!({"entity_ids": [KITCHEN]})));
    assert_eq!(answer.await.expect("an answer")["code"], 200);
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([BEDROOM]));
    ha.expect_message("unsubscribe_events").await;
    let others = |list: &Value| ids(list) == [BEDROOM, KITCHEN];
    until(&mut remote, LIVING, "group_candidates", others).await;
}

#[tokio::test]
async fn a_standby_keeps_the_group() {
    let (ha, _driver, mut remote) = with_component(&[LIVING]).await;
    let add = json!({"group_members": [KITCHEN]});
    ha.expect_message("subscribe_entities").await;
    assert_eq!(send(&mut remote, LIVING, "join", add).await, 200);
    has_members(&mut remote, LIVING, &[LIVING, KITCHEN]).await;
    let named = |list: &Value| list[1]["name"] == "Kitchen";
    until(&mut remote, LIVING, "group_members", named).await;

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    // What is known of the kitchen is needed before it is read again.
    ha.hold("subscribe_entities");
    event(&mut remote, "exit_standby").await;
    ha.expect_message("subscribe_entities").await;
    let living = attributes(&mut remote, LIVING).await;
    assert_eq!(ids(&living["group_members"]), [LIVING, KITCHEN]);
    assert_eq!(living["group_members"][1]["name"], "Kitchen");
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM, KITCHEN]);
}

#[tokio::test]
async fn a_refused_subscription_leaves_what_is_known() {
    let ha = FakeHa::builder().component().start().await;
    add_players(&ha);
    ha.add_remote(NAME, &[LIVING]);
    ha.answer_always("subscribe_entities", Answer::error("unknown_error", "no"));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[LIVING, KITCHEN]).await;
    available(&mut remote).await;
    ha.expect_message("subscribe_entities").await;
    tokio::time::sleep(QUIET).await;
    let living = attributes(&mut remote, LIVING).await;
    assert!(
        ids(&living["group_candidates"]).contains(&KITCHEN),
        "{living}"
    );
    assert_eq!(living["group_volume"], 40);
}

#[tokio::test]
async fn without_the_component_the_other_players_are_followed_as_well() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    let others = |list: &Value| ids(list) == [BEDROOM, KITCHEN];
    until(&mut remote, LIVING, "group_candidates", others).await;
    // One subscription for what the Remote uses, and one for the players it does not use.
    let used = ha.expect_message("subscribe_entities").await;
    assert_eq!(used["entity_ids"], json!([LIVING]));
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([BEDROOM, KITCHEN]));

    let mut louder = player(0.6);
    louder["group_members"] = json!([LIVING, KITCHEN]);
    ha.set_state(KITCHEN, "playing", louder);
    until(&mut remote, LIVING, "group_volume", |now| *now == 60).await;
    ha.remove_state(BEDROOM);
    let gone = |list: &Value| ids(list) == [KITCHEN];
    until(&mut remote, LIVING, "group_candidates", gone).await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("subscribe_entities").len(), 2);
}

/// The living room and the kitchen in the registry, as players of an integration other than Music
/// Assistant: that the living room can be grouped is known from its state only.
fn register_two_players(ha: &FakeHa) {
    for id in [LIVING, KITCHEN] {
        ha.register(&RegistryEntry::new(id, "sonos"));
    }
}

/// Home Assistant gets the states of the two players, the one no Remote uses first. By then the
/// driver has read what it reads after connecting, with the registry.
async fn the_players_come(ha: &FakeHa, remote: &mut TestRemote) {
    tokio::time::sleep(QUIET).await;
    ha.set_state(KITCHEN, "idle", player(0.2));
    ha.set_state(LIVING, "idle", player(0.4));
    message(remote, "entity_available", LIVING).await;
    let kitchen = |list: &Value| ids(list) == [KITCHEN];
    until(remote, LIVING, "group_candidates", kitchen).await;
}

/// Home Assistant has the registry when it starts, and the states of an integration later.
#[tokio::test]
async fn players_that_come_while_home_assistant_starts_are_followed() {
    let ha = FakeHa::start().await;
    register_two_players(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    subscribe(&mut remote, &[LIVING]).await;
    let used = ha.expect_message("subscribe_entities").await;
    assert_eq!(used["entity_ids"], json!([LIVING]));
    the_players_come(&ha, &mut remote).await;
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([KITCHEN]));
}

#[tokio::test]
async fn after_a_restart_of_home_assistant_the_other_players_are_followed_again() {
    let ha = FakeHa::start().await;
    register_two_players(&ha);
    for id in [LIVING, KITCHEN] {
        ha.set_state(id, "idle", player(0.3));
    }
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[LIVING]).await;
    let kitchen = |list: &Value| ids(list) == [KITCHEN];
    until(&mut remote, LIVING, "group_candidates", kitchen).await;
    // What the Remote was told so far is read.
    heard(&mut remote, QUIET).await;

    ha.refuse_connections(true);
    ha.close_connections(1000);
    ha.expect_end().await;
    ha.remove_state(LIVING);
    ha.remove_state(KITCHEN);
    ha.refuse_connections(false);
    message(&mut remote, "entity_removed", LIVING).await;
    the_players_come(&ha, &mut remote).await;
    // The kitchen is unplugged: only a player that is followed tells.
    let unplugged = json!({"supported_features": FEATURES});
    ha.set_state(KITCHEN, "unavailable", unplugged);
    let nobody = |list: &Value| ids(list).is_empty();
    until(&mut remote, LIVING, "group_candidates", nobody).await;
}

#[tokio::test]
async fn while_a_remote_is_subscribed_to_all_the_players_are_not_followed_again() {
    let ha = FakeHa::start().await;
    add_players(&ha);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    let answer = remote.request("subscribe_events", None).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
    let all = ha.expect_message("subscribe_entities").await;
    assert_eq!(all.get("entity_ids"), None);
    let others = |list: &Value| ids(list) == [BEDROOM, KITCHEN];
    until(&mut remote, LIVING, "group_candidates", others).await;

    ha.remove_state(BEDROOM);
    let gone = |list: &Value| ids(list) == [KITCHEN];
    until(&mut remote, LIVING, "group_candidates", gone).await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("subscribe_entities").len(), 1);
}

/// The living room leads the kitchen, and the bedroom plays something else.
async fn group_and_play(ha: &FakeHa, remote: &mut TestRemote) {
    let add = json!({"group_members": [KITCHEN]});
    assert_eq!(send(remote, LIVING, "join", add).await, 200);
    has_members(remote, LIVING, &[LIVING, KITCHEN]).await;
    let named = |list: &Value| list[1]["name"] == "Kitchen";
    until(remote, LIVING, "group_members", named).await;
    let mut playing = player(0.3);
    playing["friendly_name"] = "Bedroom".into();
    playing["active_queue"] = "bedroom".into();
    ha.set_state(BEDROOM, "playing", playing);
    let bedroom = |list: &Value| ids(list) == [BEDROOM];
    until(remote, LIVING, "transfer_sources", bedroom).await;
}

/// The living room as it is alone.
fn alone() -> Value {
    let mut alone = player(0.4);
    alone["friendly_name"] = "Living room".into();
    alone["active_queue"] = "living".into();
    alone
}

/// The Remote sleeps until the connection to Home Assistant has ended, and has read everything
/// it was sent.
async fn standby(ha: &FakeHa, remote: &mut TestRemote) {
    event(remote, "enter_standby").await;
    ha.expect_end().await;
    heard(remote, QUIET).await;
}

/// The attributes in the next change of a player that has this one.
async fn changed(remote: &mut TestRemote, id: &str, name: &str) -> Value {
    loop {
        let change = message(remote, "entity_change", id).await;
        if change["attributes"].get(name).is_some() {
            return change["attributes"].clone();
        }
    }
}

#[tokio::test]
async fn a_player_that_is_gone_after_a_standby_is_in_no_group() {
    let ha = FakeHa::start().await;
    let (office, sonos) = ("media_player.office", "media_player.sonos");
    ha.register(&RegistryEntry::new(office, "music_assistant"));
    let mut given = player(0.1);
    given["friendly_name"] = "Office".into();
    ha.set_state(office, "idle", given);
    ha.register(&RegistryEntry::new(sonos, "sonos"));
    ha.set_state(sonos, "idle", player(0.1));
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    group_and_play(&ha, &mut remote).await;

    // Their entries in the registry stay.
    standby(&ha, &mut remote).await;
    ha.set_state(LIVING, "playing", alone());
    ha.remove_state(KITCHEN);
    ha.remove_state(BEDROOM);
    event(&mut remote, "exit_standby").await;
    // In one change: the office was a candidate all the time.
    let living = changed(&mut remote, LIVING, "group_members").await;
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(ids(&living["group_candidates"]), [office]);
    assert_eq!(living["transfer_sources"], json!([]));

    // A player that is offered and was not read again still has what its commands need.
    assert_eq!(send(&mut remote, sonos, "unjoin", json!({})).await, 200);
    // The kitchen is still followed.
    let mut back = player(0.2);
    back["friendly_name"] = "Kitchen".into();
    ha.set_state(KITCHEN, "idle", back);
    let both = |list: &Value| ids(list) == [KITCHEN, office];
    until(&mut remote, LIVING, "group_candidates", both).await;
}

#[tokio::test]
async fn with_the_component_a_player_that_is_gone_after_a_standby_is_in_no_group() {
    let (ha, _driver, mut remote) = with_component(&[LIVING]).await;
    ha.expect_message("subscribe_entities").await;
    group_and_play(&ha, &mut remote).await;

    standby(&ha, &mut remote).await;
    ha.set_state(LIVING, "playing", alone());
    ha.remove_state(KITCHEN);
    ha.remove_state(BEDROOM);
    // Until the players are read again, what was known of them last holds.
    ha.hold("subscribe_entities");
    event(&mut remote, "exit_standby").await;
    ha.expect_message("subscribe_entities").await;
    let living = attributes(&mut remote, LIVING).await;
    assert_eq!(ids(&living["group_members"]), [LIVING, KITCHEN]);
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM, KITCHEN]);
    ha.release("subscribe_entities");
    let living = changed(&mut remote, LIVING, "group_members").await;
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(living["group_candidates"], json!([]));
    assert_eq!(living["transfer_sources"], json!([]));
}

#[tokio::test]
async fn an_unavailable_player_keeps_its_group_over_a_standby() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    // Only the leader reports the group, and the Remote does not use it.
    let mut leads = player(0.3);
    leads["friendly_name"] = "Bedroom".into();
    leads["group_members"] = json!([BEDROOM, LIVING]);
    ha.set_state(BEDROOM, "playing", leads);
    has_members(&mut remote, LIVING, &[BEDROOM, LIVING]).await;

    standby(&ha, &mut remote).await;
    let unplugged = json!({"friendly_name": "Bedroom", "supported_features": FEATURES});
    ha.set_state(BEDROOM, "unavailable", unplugged);
    ha.remove_state(KITCHEN);
    event(&mut remote, "exit_standby").await;
    // Nobody can add the bedroom now, and the kitchen is gone.
    let living = changed(&mut remote, LIVING, "group_candidates").await;
    assert_eq!(living["group_candidates"], json!([]));
    let living = attributes(&mut remote, LIVING).await;
    assert_eq!(ids(&living["group_members"]), [BEDROOM, LIVING]);
    assert_eq!(living["group_members"][0]["name"], "Bedroom");
}

/// The kitchen is removed from Home Assistant, with its entry in the registry.
fn remove_the_kitchen(ha: &FakeHa) {
    ha.set_state(LIVING, "playing", alone());
    ha.remove_state(KITCHEN);
    let entries = [LIVING, BEDROOM].map(|id| json!({"ei": id, "pl": "music_assistant"}));
    let registry = Answer::Result(json!({"entities": entries}));
    ha.answer_always(REGISTRY, registry);
}

#[tokio::test]
async fn a_player_that_is_gone_with_its_entry_in_the_registry_is_in_no_group() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    group_and_play(&ha, &mut remote).await;

    standby(&ha, &mut remote).await;
    remove_the_kitchen(&ha);
    event(&mut remote, "exit_standby").await;
    let living = changed(&mut remote, LIVING, "group_members").await;
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM]);
}

#[tokio::test]
async fn a_player_that_left_the_registry_before_the_others_are_followed_is_in_no_group() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    group_and_play(&ha, &mut remote).await;

    // The Remote uses nothing when it wakes up: the registry is read before a player is followed.
    unsubscribe(&mut remote, &[LIVING]).await;
    standby(&ha, &mut remote).await;
    remove_the_kitchen(&ha);
    ha.skip_record();
    event(&mut remote, "exit_standby").await;
    ha.expect_message(REGISTRY).await;
    tokio::time::sleep(QUIET).await;
    subscribe(&mut remote, &[LIVING]).await;
    let living = attributes(&mut remote, LIVING).await;
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM]);
}

#[tokio::test]
async fn players_that_are_followed_anew_before_they_were_read_are_read_then() {
    let (ha, _driver, mut remote) = with_component(&[LIVING]).await;
    ha.expect_message("subscribe_entities").await;
    group_and_play(&ha, &mut remote).await;

    standby(&ha, &mut remote).await;
    ha.set_state(LIVING, "playing", alone());
    ha.remove_state(KITCHEN);
    ha.hold("subscribe_entities");
    event(&mut remote, "exit_standby").await;
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([BEDROOM, KITCHEN]));
    // The Remote uses the bedroom before Home Assistant has answered: the kitchen is named again.
    let answer = remote.request("subscribe_events", Some(json!({"entity_ids": [BEDROOM]})));
    assert_eq!(answer.await.expect("an answer")["code"], 200);
    let follow = ha.expect_message("subscribe_entities").await;
    assert_eq!(follow["entity_ids"], json!([KITCHEN]));
    ha.release("subscribe_entities");
    let living = changed(&mut remote, LIVING, "group_members").await;
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM]);
}

#[tokio::test]
async fn of_more_players_than_are_followed_only_one_that_was_read_is_gone() {
    let ha = FakeHa::start().await;
    // With the kitchen and the bedroom, one more than are followed: the last one is not read.
    let zones: Vec<String> = (1..200)
        .map(|n| format!("media_player.zone_{n:03}"))
        .collect();
    for zone in &zones {
        ha.register(&RegistryEntry::new(zone, "music_assistant"));
        ha.set_state(zone, "idle", player(0.1));
    }
    let (_driver, mut remote) = start(&ha, &[LIVING]).await;
    let all = |list: &Value| ids(list).len() == 201;
    until(&mut remote, LIVING, "group_candidates", all).await;

    standby(&ha, &mut remote).await;
    ha.remove_state(KITCHEN);
    event(&mut remote, "exit_standby").await;
    let living = changed(&mut remote, LIVING, "group_candidates").await;
    let candidates = ids(&living["group_candidates"]);
    assert_eq!(candidates.len(), 200);
    assert!(!candidates.contains(&KITCHEN));
    assert_eq!(candidates.last().copied(), zones.last().map(String::as_str));
}
