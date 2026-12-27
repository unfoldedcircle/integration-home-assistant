// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! States, events, services, the registry and the translations.

use fake_ha::{FakeHa, RegistryEntry};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use crate::client::{Client, error, result_of};

async fn subscribe(client: &mut Client, members: Value) -> u64 {
    let id = client.ask("subscribe_events", members).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    id
}

fn time(value: &Value) -> OffsetDateTime {
    let text = value.as_str().expect("a time");
    OffsetDateTime::parse(text, &Rfc3339).expect("a time")
}

#[tokio::test]
async fn a_state_has_every_member() {
    let ha = FakeHa::start().await;
    let before = OffsetDateTime::now_utc() - Duration::milliseconds(1);
    ha.set_state("light.kitchen", "on", json!({"brightness": 120}));
    let mut client = Client::connect(&ha).await;
    let states = client.request("get_states", json!({})).await;
    let state = &states[0];
    let changed = &state["last_changed"];
    assert!(time(changed) >= before && time(changed) <= OffsetDateTime::now_utc());
    assert!(changed.as_str().expect("a text").ends_with("+00:00"));
    let id = &state["context"]["id"];
    assert_eq!(id.as_str().map(str::len), Some(26));
    assert_eq!(
        states,
        json!([{
            "entity_id": "light.kitchen",
            "state": "on",
            "attributes": {"brightness": 120},
            "last_changed": changed,
            "last_reported": changed,
            "last_updated": changed,
            "context": {"id": id, "parent_id": null, "user_id": null},
        }])
    );
}

#[tokio::test]
async fn a_new_a_changed_and_a_removed_entity_are_events() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let id = subscribe(&mut client, json!({"event_type": "state_changed"})).await;

    ha.set_state("light.kitchen", "off", json!({}));
    let new = client.event(id).await;
    let state = new["data"]["new_state"].clone();
    assert_eq!(
        new,
        json!({
            "event_type": "state_changed",
            "data": {"entity_id": "light.kitchen", "old_state": null, "new_state": state},
            "origin": "LOCAL",
            "time_fired": state["last_updated"],
            "context": state["context"],
        })
    );

    // Only an attribute: the state has not changed since.
    ha.set_state("light.kitchen", "off", json!({"brightness": 1}));
    let changed = client.event(id).await["data"].take();
    assert_eq!(changed["old_state"], state);
    let state = &changed["new_state"];
    assert_eq!(state["last_changed"], changed["old_state"]["last_changed"]);
    assert_eq!(state["attributes"], json!({"brightness": 1}));

    // Nothing changed: no event.
    ha.set_clock_offset(60);
    ha.set_state("light.kitchen", "off", json!({"brightness": 1}));
    client.nothing_more().await;
    let states = client.request("get_states", json!({})).await;
    let mut reported = states[0].clone();
    let since = time(&reported["last_reported"]) - time(&state["last_reported"]);
    assert!(since > Duration::seconds(59), "{since}");
    reported["last_reported"] = state["last_reported"].clone();
    assert_eq!(reported, *state);

    ha.remove_state("light.kitchen");
    let removed = client.event(id).await["data"].take();
    assert_eq!(removed["entity_id"], "light.kitchen");
    assert_eq!(removed["new_state"], Value::Null);
    assert_eq!(removed["old_state"]["attributes"], json!({"brightness": 1}));
    ha.remove_state("light.kitchen");
    client.nothing_more().await;
    assert_eq!(client.request("get_states", json!({})).await, json!([]));
}

#[tokio::test]
async fn each_subscription_gets_its_events_until_it_ends() {
    let ha = FakeHa::start().await;
    let mut client = Client::connect(&ha).await;
    let states = subscribe(&mut client, json!({"event_type": "state_changed"})).await;
    let all = subscribe(&mut client, json!({})).await;
    subscribe(&mut client, json!({"event_type": "call_service"})).await;

    ha.set_state("switch.pump", "on", json!({}));
    client.event(states).await;
    client.event(all).await;
    client.nothing_more().await;

    let end = json!({"subscription": states});
    let ended = client.request("unsubscribe_events", end.clone()).await;
    assert_eq!(ended, Value::Null);
    ha.set_state("switch.pump", "off", json!({}));
    client.event(all).await;
    client.nothing_more().await;
    let unknown = client.refused("unsubscribe_events", end).await;
    assert_eq!(unknown, error("not_found", "Subscription not found."));
}

#[tokio::test]
async fn the_clock_can_be_ahead() {
    let ha = FakeHa::start().await;
    ha.set_clock_offset(3600);
    ha.set_state("sensor.a", "1", json!({}));
    let mut client = Client::connect(&ha).await;
    let states = client.request("get_states", json!({})).await;
    let ahead = time(&states[0]["last_updated"]) - OffsetDateTime::now_utc();
    assert!(ahead > Duration::minutes(59), "{ahead}");
}

#[tokio::test]
async fn a_service_call_is_confirmed_and_changes_no_state() {
    let ha = FakeHa::start().await;
    ha.set_state("light.kitchen", "off", json!({}));
    ha.remove_service("light", "explode");
    let mut client = Client::connect(&ha).await;
    subscribe(&mut client, json!({})).await;

    let call = json!({
        "domain": "light",
        "service": "turn_on",
        "service_data": {"brightness": 5},
        "target": {"entity_id": "light.kitchen"},
    });
    let result = client.request("call_service", call.clone()).await;
    let id = &result["context"]["id"];
    assert!(id.is_string());
    let user = &result["context"]["user_id"];
    assert!(user.is_string());
    let context = json!({"id": id, "parent_id": null, "user_id": user});
    assert_eq!(result, json!({"context": context}));
    client.nothing_more().await;
    let states = client.request("get_states", json!({})).await;
    assert_eq!(states[0]["state"], "off");

    let missing = json!({"domain": "light", "service": "explode"});
    let id = client.ask("call_service", missing).await;
    let service = json!({"domain": "light", "service": "explode"});
    assert_eq!(
        client.next().await,
        json!({"id": id, "type": "result", "success": false, "error": {
            "code": "not_found",
            "message": "Service light.explode not found.",
            "translation_key": "service_not_found",
            "translation_placeholders": service,
            "translation_domain": "homeassistant",
        }})
    );
    let (code, text) = client.refused("call_service", json!({"domain": "a"})).await;
    assert_eq!(code, "invalid_format");
    assert!(text.contains("service"), "{text}");
}

#[tokio::test]
async fn the_registry_leaves_out_what_an_entity_does_not_have() {
    let ha = FakeHa::start().await;
    ha.register(&RegistryEntry::new("light.kitchen", "hue"));
    let sensor = RegistryEntry::new("sensor.washer", "miele");
    ha.register(&sensor.precision(1).translation_key("program"));
    let mut client = Client::connect(&ha).await;
    let kind = "config/entity_registry/list_for_display";
    let list = client.request(kind, json!({})).await;
    let light = json!({"ei": "light.kitchen", "lb": [], "pl": "hue"});
    let sensor = json!({"ei": "sensor.washer", "lb": [], "pl": "miele", "dp": 1, "tk": "program"});
    let categories = json!({"0": "config", "1": "diagnostic"});
    assert_eq!(
        list,
        json!({"entity_categories": categories, "entities": [light, sensor]})
    );
    let one = json!({"entity_ids": ["sensor.washer"]});
    assert_eq!(client.request(kind, one).await["entities"], json!([sensor]));
}

#[tokio::test]
async fn translations_are_given_by_language_category_and_integration() {
    let ha = FakeHa::start().await;
    let washer = "component.miele.entity.sensor.program.state.cotton";
    let light = "component.hue.entity.sensor.mode.state.on";
    let class = "component.sensor.entity_component.battery.state.low";
    ha.translate("en", washer, "Cotton");
    ha.translate("de", washer, "Baumwolle");
    ha.translate("en", light, "On");
    ha.translate("en", class, "Low");
    let mut client = Client::connect(&ha).await;
    let kind = "frontend/get_translations";

    let request = json!({"language": "de", "category": "entity"});
    let german = client.request(kind, request).await;
    let resources = json!({washer: "Baumwolle", light: "On"});
    assert_eq!(german, json!({"resources": resources}));
    let request = json!({"language": "en", "category": "entity", "integration": ["miele"]});
    let one = client.request(kind, request).await;
    assert_eq!(one, json!({"resources": {washer: "Cotton"}}));
    let request = json!({"language": "de", "category": "entity_component"});
    let classes = client.request(kind, request).await;
    assert_eq!(classes, json!({"resources": {class: "Low"}}));
}

#[tokio::test]
async fn followed_entities_come_in_their_short_form() {
    let ha = FakeHa::start().await;
    ha.set_state("light.a", "on", json!({"brightness": 120, "color": "red"}));
    ha.set_state("light.b", "on", json!({}));
    let mut client = Client::connect(&ha).await;
    let only = json!({"entity_ids": ["light.a", "light.new"]});
    let id = client.ask("subscribe_entities", only).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    let first = client.event(id).await;
    let state = &first["a"]["light.a"];
    assert_eq!(state["s"], "on");
    assert_eq!(state["a"], json!({"brightness": 120, "color": "red"}));
    assert_eq!(first["a"].as_object().map(serde_json::Map::len), Some(1));

    ha.set_state("light.b", "off", json!({}));
    ha.set_state("light.a", "on", json!({"brightness": 80}));
    let change = client.event(id).await["c"]["light.a"].clone();
    assert_eq!(change["+"]["a"], json!({"brightness": 80}));
    assert_eq!(change["+"].get("s"), None);
    assert_eq!(change["-"], json!({"a": ["color"]}));
    ha.set_state("light.a", "off", json!({"brightness": 80}));
    let change = client.event(id).await["c"]["light.a"].clone();
    assert_eq!(change["+"]["s"], "off");
    assert_eq!(change["+"].get("a"), None);
    assert_eq!(change.get("-"), None);

    ha.set_state("light.new", "on", json!({}));
    assert_eq!(client.event(id).await["a"]["light.new"]["s"], "on");
    ha.remove_state("light.a");
    assert_eq!(client.event(id).await, json!({"r": ["light.a"]}));
}

#[tokio::test]
async fn the_short_form_of_no_named_entities_has_all() {
    let ha = FakeHa::start().await;
    ha.set_state("light.a", "on", json!({}));
    ha.set_state("light.b", "on", json!({}));
    let mut client = Client::connect(&ha).await;
    for members in [json!({}), json!({"entity_ids": []})] {
        let id = client.ask("subscribe_entities", members).await;
        assert_eq!(client.next().await, result_of(id, &Value::Null));
        let first = client.event(id).await;
        assert_eq!(first["a"].as_object().map(serde_json::Map::len), Some(2));
        let end = json!({"subscription": id});
        client.request("unsubscribe_events", end).await;
    }
    assert_eq!(ha.messages("subscribe_entities").len(), 2);

    let id = client.ask("subscribe_entities", json!({})).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    client.event(id).await;
    ha.set_state("light.c", "on", json!({}));
    assert_eq!(client.event(id).await["a"]["light.c"]["s"], "on");
}

#[tokio::test]
async fn an_identifier_that_is_none_refuses_the_subscription() {
    let ha = FakeHa::start().await;
    ha.set_state("light.a", "on", json!({}));
    let mut client = Client::connect(&ha).await;
    let odd = [
        "assist",
        "",
        ".a",
        "light.",
        "a.b.c",
        "_light.a",
        "light_.a",
        "light._a",
        "light.a_",
        "light.a__b",
        "li__ght.a",
        "light.a-b",
        "light.a b",
        " light.a",
        "light.\u{e4}",
    ];
    for id in odd {
        let members = json!({"entity_ids": ["light.a", id]});
        let (code, text) = client.refused("subscribe_entities", members).await;
        assert_eq!(code, "invalid_format", "{id:?}");
        assert!(text.contains("entity_ids"), "{text}");
    }
    let members = json!({"entity_ids": "light.a,assist"});
    let (code, _) = client.refused("subscribe_entities", members).await;
    assert_eq!(code, "invalid_format");
    // Nothing is subscribed.
    ha.set_state("light.a", "off", json!({}));
    client.nothing_more().await;
}

#[tokio::test]
async fn the_identifiers_of_a_subscription_are_lowercased() {
    let ha = FakeHa::start().await;
    let ids = ["light.a", "1.2", "a_b.c_d_1"];
    for id in ids {
        ha.set_state(id, "on", json!({}));
    }
    let mut client = Client::connect(&ha).await;
    let lists = [
        json!(["LIGHT.A", "1.2", "A_b.C_d_1"]),
        json!("Light.A, 1.2 ,a_b.c_d_1"),
    ];
    for list in lists {
        let members = json!({"entity_ids": list});
        let id = client.ask("subscribe_entities", members).await;
        assert_eq!(client.next().await, result_of(id, &Value::Null));
        let first = client.event(id).await;
        assert_eq!(first["a"].as_object().map(serde_json::Map::len), Some(3));
        ha.set_state("light.a", "off", json!({}));
        assert_eq!(client.event(id).await["c"]["light.a"]["+"]["s"], "off");
        ha.set_state("light.a", "on", json!({}));
        client.event(id).await;
        let end = json!({"subscription": id});
        client.request("unsubscribe_events", end).await;
    }
}

#[tokio::test]
async fn the_short_form_has_one_time_of_a_change() {
    let ha = FakeHa::start().await;
    ha.set_clock_offset(3600);
    ha.set_state("light.a", "on", json!({}));
    let mut client = Client::connect(&ha).await;
    let only = json!({"entity_ids": ["light.a", "light.b"]});
    let id = client.ask("subscribe_entities", only.clone()).await;
    assert_eq!(client.next().await, result_of(id, &Value::Null));
    let state = client.event(id).await["a"]["light.a"].clone();
    let changed = state["lc"].as_f64().expect("a number");
    let now = (OffsetDateTime::now_utc() - OffsetDateTime::UNIX_EPOCH).as_seconds_f64();
    assert!((changed - now - 3600.0).abs() < 60.0, "{changed} at {now}");
    assert_eq!(state.get("lu"), None);

    // Only an attribute: the state has not changed.
    ha.set_state("light.a", "on", json!({"brightness": 80}));
    let change = client.event(id).await["c"]["light.a"]["+"].clone();
    let updated = change["lu"].as_f64().expect("a number");
    assert!(updated > changed);
    assert_eq!(change.get("lc"), None);
    ha.set_state("light.a", "off", json!({"brightness": 80}));
    let change = client.event(id).await["c"]["light.a"]["+"].clone();
    assert!(change["lc"].as_f64().expect("a number") > updated);
    assert_eq!(change.get("lu"), None);
    ha.set_state("light.b", "on", json!({}));
    let added = client.event(id).await["a"]["light.b"].clone();
    assert!(added["lc"].is_f64());

    // A state that was updated after its last change has both.
    ha.set_state("light.a", "off", json!({"brightness": 90}));
    client.event(id).await;
    let again = client.ask("subscribe_entities", only).await;
    assert_eq!(client.next().await, result_of(again, &Value::Null));
    let state = client.event(again).await["a"]["light.a"].clone();
    assert!(state["lu"].as_f64() > state["lc"].as_f64());
}

#[tokio::test]
async fn players_join_leave_and_take_over_a_playback() {
    let ha = FakeHa::start().await;
    ha.simulate_players();
    let players = ["media_player.a", "media_player.b", "media_player.c"];
    for player in players {
        ha.set_state(player, "idle", json!({"group_members": []}));
    }
    let [a, b, c] = players;
    ha.set_state(
        a,
        "playing",
        json!({"group_members": [], "active_queue": a}),
    );
    let mut client = Client::connect(&ha).await;
    let states = async |client: &mut Client| {
        let states = client.request("get_states", json!({})).await;
        let states = states.as_array().expect("a list").clone();
        states
            .into_iter()
            .map(|state| json!([state["state"], state["attributes"]["group_members"]]))
            .collect::<Vec<_>>()
    };
    let call = |domain: &str, service: &str, player: &str, data: Value| json!({"domain": domain, "service": service, "target": {"entity_id": player}, "service_data": data});
    let join = call("media_player", "join", a, json!({"group_members": [b, c]}));
    client.request("call_service", join).await;
    let all = json!([a, b, c]);
    let expected = [
        json!(["playing", all]),
        json!(["idle", all]),
        json!(["idle", all]),
    ];
    assert_eq!(states(&mut client).await, expected);

    // The leader leaves, and then there is only one.
    client
        .request("call_service", call("media_player", "unjoin", a, json!({})))
        .await;
    let expected = [
        json!(["playing", []]),
        json!(["idle", [b, c]]),
        json!(["idle", [b, c]]),
    ];
    assert_eq!(states(&mut client).await, expected);
    let transfer = call(
        "music_assistant",
        "transfer_queue",
        c,
        json!({"source_player": a}),
    );
    client.request("call_service", transfer).await;
    let expected = [
        json!(["idle", []]),
        json!(["idle", []]),
        json!(["playing", []]),
    ];
    assert_eq!(states(&mut client).await, expected);
}
