// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The messages of the Unfolded Circle component.

use fake_ha::FakeHa;
use serde_json::{Value, json};

use crate::client::{Client, result_of};

const STATES: &str = "unfoldedcircle/entities/states";
const SUBSCRIBE: &str = "unfoldedcircle/event/entities/subscribe";
const CHOICE: &str = "unfoldedcircle/event/configure/subscribe";

async fn home() -> FakeHa {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_state("media_player.tv", "playing", json!({}));
    ha.set_state("switch.pump", "off", json!({}));
    ha
}

async fn subscribe(client: &mut Client, kind: &str, data: Value) -> u64 {
    let id = client.ask(kind, json!({"data": data})).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    id
}

fn names(states: &Value) -> Vec<&str> {
    let states = states.as_array().expect("a list").iter();
    let names = states.map(|state| state["entity_id"].as_str().expect("a name"));
    names.collect()
}

#[tokio::test]
async fn it_can_appear_and_go_on_an_open_connection() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let info = "unfoldedcircle/info";
    let (code, _) = client.refused(info, json!({})).await;
    assert_eq!(code, "unknown_command");

    ha.set_component(true);
    let id = client.ask(info, json!({"data": {"a": 1}})).await;
    assert_eq!(
        client.next().await,
        json!({
            "id": id,
            "type": "result",
            "success": true,
            "result": {"state": "CONNECTED", "cat": "DEVICE", "version": "1.0.0"},
            "message": null,
            "data": {"a": 1, "version": "1.1"},
        })
    );
    subscribe(&mut client, SUBSCRIBE, json!({"entities": ["light.a"]})).await;

    ha.set_component(false);
    ha.set_state("light.a", "on", json!({}));
    let (code, _) = client.refused(info, json!({})).await;
    assert_eq!(code, "unknown_command");
}

#[tokio::test]
async fn a_subscription_starts_with_the_media_players_and_has_only_the_data() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    ha.add_remote("remote", &["light.kitchen"]);
    let entities = json!(["light.kitchen", "media_player.tv", "media_player.gone"]);
    let data = json!({"entities": entities, "client_id": "remote"});
    let id = subscribe(&mut client, SUBSCRIBE, data).await;
    let first = client.event(id).await;
    let state = &first["data"]["new_state"];
    assert_eq!(state["state"], "playing");
    let data = json!({"entity_id": "media_player.tv", "new_state": state, "old_state": null});
    assert_eq!(first, json!({"data": data}));
    // The entities a Remote uses count as chosen.
    let chosen = ha.chosen_entities("remote").expect("a known Remote");
    assert_eq!(json!(chosen), entities);

    ha.set_state("switch.pump", "on", json!({}));
    client.nothing_more().await;
    ha.set_state("light.kitchen", "off", json!({}));
    let event = client.event(id).await;
    let (old, new) = (&event["data"]["old_state"], &event["data"]["new_state"]);
    assert_eq!(
        (&old["state"], &new["state"]),
        (&json!("on"), &json!("off"))
    );
    let data = json!({"entity_id": "light.kitchen", "new_state": new, "old_state": old});
    assert_eq!(event, json!({"data": data}));
}

#[tokio::test]
async fn a_subscription_needs_data() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    for kind in [SUBSCRIBE, CHOICE] {
        let (code, _) = client.refused(kind, json!({})).await;
        assert_eq!(code, "unknown_error");
    }
}

#[tokio::test]
async fn an_unsubscription_always_succeeds() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let light = json!({"entities": ["light.kitchen"]});
    let id = subscribe(&mut client, SUBSCRIBE, light).await;
    let choice = subscribe(&mut client, CHOICE, json!({"client_id": "remote"})).await;
    for (kind, id) in [
        ("unfoldedcircle/event/entities/unsubscribe", id),
        ("unfoldedcircle/event/entities/unsubscribe", 999),
        ("unfoldedcircle/event/configure/unsubscribe", choice),
    ] {
        subscribe(&mut client, kind, json!({"subscription_id": id})).await;
    }
    ha.set_state("light.kitchen", "off", json!({}));
    ha.choose_entities("remote", &["light.kitchen"]);
    client.nothing_more().await;
}

#[tokio::test]
async fn states_are_all_or_the_listed_and_the_chosen_ones() {
    let ha = home().await;
    ha.add_remote("remote", &["switch.pump"]);
    let mut client = Client::connect(&ha).await;

    let all = client.request(STATES, json!({})).await;
    let every = ["light.kitchen", "media_player.tv", "switch.pump"];
    assert_eq!(names(&all), every);
    let none = json!({"data": {"entity_ids": [], "client_id": "remote"}});
    assert_eq!(names(&client.request(STATES, none).await), every);

    let listed = ["light.kitchen", "light.gone"];
    let stranger = json!({"data": {"entity_ids": listed, "client_id": "stranger"}});
    let states = client.request(STATES, stranger).await;
    assert_eq!(names(&states), ["light.kitchen"]);
    assert_eq!(ha.chosen_entities("stranger"), None);

    let known = json!({"data": {"entity_ids": listed, "client_id": "remote"}});
    let states = client.request(STATES, known).await;
    assert_eq!(names(&states), ["light.kitchen", "switch.pump"]);
    // A listed entity counts as chosen from then on.
    let chosen = ha.chosen_entities("remote").expect("a known Remote");
    assert_eq!(chosen, ["switch.pump", "light.kitchen", "light.gone"]);
}

#[tokio::test]
async fn a_subscribed_remote_hears_what_a_user_chooses() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let id = subscribe(&mut client, CHOICE, json!({"client_id": "remote"})).await;
    ha.choose_entities("other", &["switch.pump"]);
    client.nothing_more().await;
    ha.choose_entities("remote", &["light.kitchen", "light.gone"]);
    let event = client.event(id).await;
    assert_eq!(names(&event["data"]), ["light.kitchen"]);
    assert_eq!(event.as_object().map(serde_json::Map::len), Some(1));
}

#[tokio::test]
async fn loading_a_component_is_an_event_and_makes_no_messages_known() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let loaded = json!({"event_type": "component_loaded"});
    let id = client.ask("subscribe_events", loaded).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    // Another type of event.
    ha.set_state("light.kitchen", "on", json!({}));

    ha.load_component("unfoldedcircle");
    let event = client.event(id).await;
    assert_eq!(event["event_type"], "component_loaded");
    assert_eq!(event["data"], json!({"component": "unfoldedcircle"}));
    for member in ["origin", "time_fired", "context"] {
        assert!(!event[member].is_null(), "{member}");
    }
    let (code, _) = client.refused("unfoldedcircle/info", json!({})).await;
    assert_eq!(code, "unknown_command");

    ha.set_component(true);
    client.ask("unfoldedcircle/info", json!({})).await;
    assert_eq!(client.next().await["success"], true);
    client.nothing_more().await;
}
