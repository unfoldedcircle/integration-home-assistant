// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Media players: what a Remote is told about one, and browsing and searching its media.

mod common;

use std::time::Duration;

use common::{Driver, QUIET, available, event, heard, subscribe};
use fake_ha::{Activity, Answer, FakeHa, MediaItem};
use serde_json::{Value, json};
use tokio::time::Instant;
use ucr_integration_testing::TestRemote;

const PLAYER: &str = "media_player.living_room";
const BROWSE: &str = "media_player/browse_media";
const SEARCH: &str = "media_player/search_media";
const SEARCH_SOURCE: &str = "media_source/search_media";

/// The driver with this player, and a Remote that uses it.
async fn start(ha: &FakeHa, state: &str, attributes: Value) -> (Driver, TestRemote) {
    ha.set_state(PLAYER, state, attributes);
    let driver = Driver::start(ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[PLAYER]).await;
    // What it was told about the first list.
    heard(&mut remote, Duration::from_millis(100)).await;
    (driver, remote)
}

/// The attributes of the player in the entity states.
async fn attributes(remote: &mut TestRemote) -> Value {
    let answer = remote.request("get_entity_states", None).await;
    answer.expect("an answer")["msg_data"][0]["attributes"].clone()
}

/// The attributes of the next change.
async fn change(remote: &mut TestRemote) -> Value {
    let change = remote.expect_event("entity_change").await;
    change.expect("a change")["msg_data"]["attributes"].clone()
}

fn unix_time(time: &Value) -> f64 {
    use time::format_description::well_known::Rfc3339;
    let time = time.as_str().expect("a text");
    let time = time::OffsetDateTime::parse(time, &Rfc3339).expect("a time");
    time.unix_timestamp_nanos() as f64 / 1e9
}

fn now() -> f64 {
    let now = std::time::SystemTime::now();
    let since = now.duration_since(std::time::UNIX_EPOCH);
    since.expect("after 1970").as_secs_f64()
}

/// A time of Home Assistant so many seconds ago, on its clock.
fn updated_at(seconds_ago: f64) -> String {
    let time = std::time::SystemTime::now() - Duration::from_secs_f64(seconds_ago);
    let time = time::OffsetDateTime::from(time);
    let (hour, minute, second, micro) = time.to_hms_micro();
    format!(
        "{}T{hour:02}:{minute:02}:{second:02}.{micro:06}+00:00",
        time.date()
    )
}

#[tokio::test]
async fn a_remote_gets_the_player_with_its_attributes() {
    let ha = FakeHa::start().await;
    let given = json!({
        "friendly_name": "Living Room", "device_class": "speaker", "supported_features": 6_291_460,
        "volume_level": 0.35, "is_volume_muted": false, "media_title": "So What",
        "media_content_type": "music", "media_duration": 561.6, "source": "TV",
        "source_list": ["TV", "Radio"], "entity_picture": "/api/image?token=abc",
    });
    ha.set_state(PLAYER, "playing", given);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    let player = json!({
        "entity_id": PLAYER, "entity_type": "media_player", "name": {"en": "Living Room"},
        "device_class": "speaker",
        "features": [
            "volume", "play_media_action", "search_media", "search_media_classes", "media_duration",
            "media_position", "media_title", "media_artist", "media_album", "media_image_url",
            "media_type",
        ],
    });
    assert_eq!(available(&mut remote).await, [player]);
    subscribe(&mut remote, &[PLAYER]).await;

    let states = attributes(&mut remote).await;
    let address = ha.url().replace("ws://", "http://");
    let address = address.replace("/api/websocket", "/api/image?token=abc");
    for (name, value) in [
        ("state", json!("PLAYING")),
        ("volume", json!(35)),
        ("muted", json!(false)),
        ("media_title", json!("So What")),
        ("media_artist", Value::Null),
        ("media_position", Value::Null),
        ("media_type", json!("music")),
        ("media_duration", json!(562)),
        ("media_image_url", json!(address)),
        ("source", json!("TV")),
        ("source_list", json!(["TV", "Radio"])),
        (
            "play_media_action",
            json!(["PLAY_NOW", "PLAY_NEXT", "ADD_TO_QUEUE", "replace"]),
        ),
    ] {
        assert_eq!(states[name], value, "{name}");
        assert!(states.get(name).is_some(), "{name}");
    }
    let classes = states["search_media_classes"].as_array();
    assert_eq!(classes.expect("a list").len(), 19);
    for name in ["shuffle", "repeat", "sound_mode", "sound_mode_list"] {
        assert_eq!(states.get(name), None, "{name}");
    }
}

/// Home Assistant gives nothing for a player that is off.
#[tokio::test]
async fn a_player_that_is_switched_off_has_no_media_and_its_last_volume() {
    let ha = FakeHa::start().await;
    let given = json!({
        "volume_level": 0.35, "source": "TV", "media_title": "So What", "media_position": 5,
        "media_position_updated_at": "2026-12-15T07:30:00+00:00", "entity_picture": "/image",
    });
    let (_driver, mut remote) = start(&ha, "playing", given).await;
    ha.set_state(PLAYER, "off", json!({}));
    let expected = json!({
        "state": "OFF", "media_title": null, "media_position": null,
        "media_position_updated_at": null, "media_image_url": null,
    });
    assert_eq!(change(&mut remote).await, expected);
    let states = attributes(&mut remote).await;
    assert_eq!(
        (&states["volume"], &states["source"]),
        (&json!(35), &json!("TV"))
    );
    assert_eq!(states.get("media_title"), Some(&Value::Null));
}

#[tokio::test]
async fn changed_features_are_told_with_the_change() {
    let ha = FakeHa::start().await;
    let playing = json!({"supported_features": 16389, "media_title": "So What"});
    let (_driver, mut remote) = start(&ha, "playing", playing).await;
    ha.set_state(PLAYER, "idle", json!({"supported_features": 2048}));
    let told = remote.expect_event("entity_available").await;
    let told = told.expect("the definition");
    let features = told["msg_data"]["features"].as_array().expect("a list");
    assert_eq!(features[0], "select_source");
    assert_eq!(features.len(), 8);
    let expected = json!({"state": "ON", "media_title": null});
    assert_eq!(change(&mut remote).await, expected);

    ha.set_state(PLAYER, "playing", json!({"supported_features": 131_072}));
    let told = remote.expect_event("entity_available").await;
    let told = told.expect("the definition");
    assert_eq!(told["msg_data"]["features"][0], "browse_media");
    // The browser is there, although the player could not be browsed when it was added.
    let root = MediaItem::new("Library", "directory", "library", "root");
    ha.set_media(PLAYER, root);
    let answer = browse(&mut remote, json!({})).await;
    assert_eq!(answer["code"], 200, "{answer}");
}

#[tokio::test]
async fn numbers_are_given_as_texts() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;
    let given = json!({"media_title": 1984, "source_list": ["TV", 1]});
    ha.set_state(PLAYER, "idle", given);
    let expected = json!({"media_title": "1984", "source_list": ["TV", "1"]});
    assert_eq!(change(&mut remote).await, expected);
}

#[tokio::test]
async fn the_time_of_a_position_is_on_the_clock_of_the_driver_also_after_a_standby() {
    let ha = FakeHa::start().await;
    ha.set_clock_offset(-3600);
    // What Home Assistant gives for a position it has read so many seconds ago.
    let playing = |ago: f64, volume: f64| {
        let time = updated_at(3600.0 + ago);
        json!({"media_position": 10, "media_position_updated_at": time, "volume_level": volume})
    };
    let first = playing(20.0, 0.1);
    let (_driver, mut remote) = start(&ha, "playing", first.clone()).await;
    // Nothing is known of the clock before the first event.
    let states = attributes(&mut remote).await;
    let given = &first["media_position_updated_at"];
    assert_eq!(&states["media_position_updated_at"], given);

    // The change has the time at which it happened.
    let second = playing(10.0, 0.1);
    ha.set_state(PLAYER, "playing", second.clone());
    let changed = change(&mut remote).await;
    let converted = &changed["media_position_updated_at"];
    let age = now() - unix_time(converted);
    assert!((9.5..12.0).contains(&age), "{age}");
    assert_eq!(changed["media_position"], 10);

    // Repeated with another change: the same time, so it is not sent.
    let mut louder = second;
    louder["volume_level"] = json!(0.2);
    ha.set_state(PLAYER, "playing", louder);
    assert_eq!(change(&mut remote).await, json!({"volume": 20}));

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    ha.set_state(PLAYER, "playing", playing(3.0, 0.2));
    event(&mut remote, "exit_standby").await;
    let states = attributes(&mut remote).await;
    let age = now() - unix_time(&states["media_position_updated_at"]);
    assert!((2.5..5.0).contains(&age), "{age}");
}

#[tokio::test]
async fn the_clock_is_learned_from_a_change_of_any_used_entity_and_not_from_first_states() {
    let ha = FakeHa::start().await;
    ha.set_clock_offset(-3600);
    ha.set_state("sensor.other", "1", json!({}));
    let time = updated_at(3600.0 + 20.0);
    let playing = json!({"media_position": 10, "media_position_updated_at": time});
    let (_driver, mut remote) = start(&ha, "playing", playing).await;
    // A new subscription has every state again, and none of them has a time.
    subscribe(&mut remote, &["sensor.other"]).await;
    let states = attributes(&mut remote).await;
    assert_eq!(states["media_position_updated_at"], time);
    assert_eq!(heard(&mut remote, QUIET).await, [""; 0]);

    ha.set_state("sensor.other", "2", json!({}));
    let changed = remote.expect_event("entity_change").await;
    assert_eq!(
        changed.expect("a change")["msg_data"]["entity_id"],
        "sensor.other"
    );
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    event(&mut remote, "exit_standby").await;
    let answer = remote.request("get_entity_states", None).await;
    let answer = answer.expect("an answer");
    let states = answer["msg_data"].as_array().expect("a list");
    let player = states.iter().find(|entity| entity["entity_id"] == PLAYER);
    let converted = &player.expect("the player")["attributes"]["media_position_updated_at"];
    let age = now() - unix_time(converted);
    assert!((19.5..25.0).contains(&age), "{age}");
}

/// Some integrations give no time. A Remote would not know from when to count.
#[tokio::test]
async fn a_position_without_a_time_gets_the_time_it_came() {
    let ha = FakeHa::start().await;
    let first = json!({
        "media_title": "So What", "media_album_name": "Kind of Blue", "media_position": 10,
        "media_position_updated_at": "2026-12-15T07:30:00+00:00", "entity_picture": "/image",
    });
    let (_driver, mut remote) = start(&ha, "playing", first).await;
    let is_now = |time: &Value| (now() - unix_time(time)).abs() < 2.0;

    // The next track, of which less is known.
    let next = json!({"media_title": "Blue in Green", "media_position": 0});
    ha.set_state(PLAYER, "playing", next.clone());
    let mut changed = change(&mut remote).await;
    let time = changed["media_position_updated_at"].take();
    assert!(is_now(&time), "{time}");
    let expected = json!({
        "media_title": "Blue in Green", "media_album": null, "media_position": 0,
        "media_position_updated_at": null, "media_image_url": null,
    });
    assert_eq!(changed, expected);

    // The same position again is no new one.
    let mut louder = next;
    louder["volume_level"] = json!(0.2);
    ha.set_state(PLAYER, "playing", louder.clone());
    assert_eq!(change(&mut remote).await, json!({"volume": 20}));
    let states = attributes(&mut remote).await;
    assert_eq!(states["media_position_updated_at"], time);

    // It counts from the change of the state.
    ha.set_state(PLAYER, "paused", louder);
    let changed = change(&mut remote).await;
    assert_eq!(changed["state"], "PAUSED");
    assert_eq!(changed["media_position"], 0);
    assert!(unix_time(&changed["media_position_updated_at"]) >= unix_time(&time));

    // Without a position there is no time either.
    let alone = json!({"media_position_updated_at": "2026-12-15T07:30:00+00:00"});
    ha.set_state(PLAYER, "idle", alone);
    let changed = change(&mut remote).await;
    assert_eq!(changed["media_position"], Value::Null);
    assert_eq!(changed["media_position_updated_at"], Value::Null);
}

/// The component of Home Assistant sends no time with a change.
#[tokio::test]
async fn with_the_component_the_time_of_a_position_is_passed_on() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_clock_offset(-3600);
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;
    ha.expect("the subscription of the player", |entry| {
        let request = entry.message("unfoldedcircle/event/entities/subscribe");
        request.is_some_and(|m| m.to_string().contains(PLAYER))
    })
    .await;
    let playing = |time: &str| json!({"media_position": 5, "media_position_updated_at": time});
    for time in [
        "2026-12-15T07:30:00.123456+00:00",
        "2026-12-15T07:31:00+00:00",
    ] {
        ha.set_state(PLAYER, "playing", playing(time));
        assert_eq!(change(&mut remote).await["media_position_updated_at"], time);
    }
}

async fn ask(remote: &mut TestRemote, msg: &str, params: Value) -> Value {
    let mut data = json!({"entity_id": PLAYER});
    let params = params.as_object().expect("an object").clone();
    data.as_object_mut().expect("an object").extend(params);
    remote.request(msg, Some(data)).await.expect("an answer")
}

async fn browse(remote: &mut TestRemote, params: Value) -> Value {
    ask(remote, "browse_media", params).await
}

async fn search(remote: &mut TestRemote, params: Value) -> Value {
    ask(remote, "search_media", params).await
}

/// The next message of this type without its identifier and type.
async fn asked(ha: &FakeHa, kind: &str) -> Value {
    let mut message = ha.expect_message(kind).await;
    let members = message.as_object_mut().expect("an object");
    members.remove("id");
    members.remove("type");
    message
}

fn track(number: u32) -> MediaItem {
    let (title, id) = (format!("Track {number}"), format!("t{number}"));
    MediaItem::new(&title, "track", "music", &id).playable()
}

/// Titles of a list of media items.
fn titles(items: &Value) -> Vec<&str> {
    let items = items.as_array().expect("a list").iter();
    items
        .map(|item| item["title"].as_str().expect("a title"))
        .collect()
}

#[tokio::test]
async fn media_is_browsed_page_by_page() {
    let ha = FakeHa::start().await;
    let mut tracks: Vec<_> = (1..=25).map(track).collect();
    let camera = "media-source://camera";
    tracks.insert(
        0,
        MediaItem::new("Camera", "app", "app", camera).expandable(),
    );
    let album = MediaItem::new("Blue Hour", "album", "album", "42")
        .playable()
        .thumbnail("/api/image?token=abc")
        .children(tracks);
    let root = MediaItem::new("Library", "directory", "library", "root").children(vec![album]);
    ha.set_media(PLAYER, root);
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;

    let answer = browse(&mut remote, json!({})).await;
    assert_eq!(answer["code"], 200, "{answer}");
    assert_eq!(answer["msg"], "media_browse");
    let thumbnail = ha.url().replace("ws://", "http://");
    let thumbnail = thumbnail.replace("/api/websocket", "/api/image?token=abc");
    let expected = json!({
        "media": {
            "media_id": "root", "title": "Library", "media_class": "directory",
            "media_type": "library", "can_browse": true,
            "items": [{
                "media_id": "42", "title": "Blue Hour", "media_class": "album",
                "media_type": "album", "can_browse": true, "can_play": true,
                "thumbnail": thumbnail,
            }],
        },
        "pagination": {"page": 1, "limit": 1, "count": 1},
    });
    assert_eq!(answer["msg_data"], expected);
    assert_eq!(asked(&ha, BROWSE).await, json!({"entity_id": PLAYER}));

    for (paging, first, returned) in [
        (json!(null), Some("Track 1"), 10),
        (json!({"page": 3, "limit": 10}), Some("Track 21"), 5),
        (json!({"page": 4, "limit": 10}), None, 0),
        (json!({"page": 2}), Some("Track 11"), 10),
        (json!({"limit": 500}), Some("Track 1"), 25),
    ] {
        let params = json!({"media_id": "42", "media_type": "album", "paging": paging});
        let answer = browse(&mut remote, params).await;
        let data = &answer["msg_data"];
        assert_eq!(data["pagination"]["count"], 25, "{paging}");
        assert_eq!(data["pagination"]["limit"], returned, "{paging}");
        let page = paging["page"].as_u64().unwrap_or(1);
        assert_eq!(data["pagination"]["page"], page, "{paging}");
        match first {
            Some(first) => {
                let titles = titles(&data["media"]["items"]);
                assert_eq!((titles[0], titles.len()), (first, returned));
            }
            None => assert_eq!(data["media"].get("items"), None),
        }
        let expected =
            json!({"entity_id": PLAYER, "media_content_id": "42", "media_content_type": "album"});
        assert_eq!(asked(&ha, BROWSE).await, expected);
    }
    for paging in [json!({"page": 0}), json!({"limit": 0})] {
        assert_eq!(
            browse(&mut remote, json!({"paging": paging})).await["code"],
            400
        );
    }
}

/// All items of some integrations have an empty type, and the folders of the own media files. Home
/// Assistant refuses a request that has an identifier and no type.
#[tokio::test]
async fn an_item_with_an_empty_type_is_browsed_searched_in_and_played() {
    let ha = FakeHa::start().await;
    let id = "speaker://media/1028/service?name=Favorites";
    let item = MediaItem::new("Favorites", "directory", "", id)
        .playable()
        .searchable()
        .children(vec![track(1)]);
    let root = MediaItem::new("Library", "directory", "", "root").children(vec![item]);
    ha.set_media(PLAYER, root);
    ha.set_found(PLAYER, vec![track(1)]);
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;

    let answer = browse(&mut remote, json!({})).await;
    let item = &answer["msg_data"]["media"]["items"][0];
    assert_eq!(item["media_id"], id);
    assert_eq!(item.get("media_type"), None);
    asked(&ha, BROWSE).await;

    // The ways of a Remote to give no type, and what Home Assistant gets for each.
    for given in [
        json!({}),
        json!({"media_type": null}),
        json!({"media_type": ""}),
    ] {
        let mut params = given.clone();
        params["media_id"] = id.into();
        let answer = browse(&mut remote, params.clone()).await;
        assert_eq!(answer["code"], 200, "{given}: {answer}");
        assert_eq!(titles(&answer["msg_data"]["media"]["items"]), ["Track 1"]);
        let mut expected =
            json!({"entity_id": PLAYER, "media_content_id": id, "media_content_type": ""});
        assert_eq!(asked(&ha, BROWSE).await, expected, "{given}");

        params["query"] = "track".into();
        let answer = search(&mut remote, params.clone()).await;
        assert_eq!(answer["code"], 200, "{given}: {answer}");
        assert_eq!(titles(&answer["msg_data"]["media"]), ["Track 1"]);
        expected["search_query"] = "track".into();
        assert_eq!(asked(&ha, SEARCH).await, expected, "{given}");

        params.as_object_mut().expect("an object").remove("query");
        let command = json!({
            "entity_type": "media_player", "entity_id": PLAYER, "cmd_id": "play_media",
            "params": params,
        });
        let answer = remote.request("entity_command", Some(command)).await;
        assert_eq!(answer.expect("an answer")["code"], 200, "{given}");
        let call = ha.expect_message("call_service").await;
        assert_eq!(call["service"], "play_media");
        let data = json!({"media_content_id": id, "media_content_type": ""});
        assert_eq!(call["service_data"], data, "{given}");
    }
}

#[tokio::test]
async fn media_is_searched_in_the_player_and_in_a_media_source() {
    let ha = FakeHa::start().await;
    ha.set_found(PLAYER, (1..=12).map(track).collect());
    ha.set_found_in_sources(vec![track(99)]);
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;

    let params = json!({"query": "track", "paging": {"page": 2, "limit": 10}});
    let answer = search(&mut remote, params).await;
    assert_eq!(answer["msg"], "media_search");
    let data = &answer["msg_data"];
    assert_eq!(titles(&data["media"]), ["Track 11", "Track 12"]);
    assert_eq!(
        data["pagination"],
        json!({"page": 2, "limit": 2, "count": 12})
    );
    let expected = json!({"entity_id": PLAYER, "search_query": "track"});
    assert_eq!(asked(&ha, SEARCH).await, expected);

    let radio = "media-source://radio_browser";
    let params = json!({
        "query": "jazz", "media_id": radio, "media_type": "app",
        "filter": {"media_classes": ["music"]},
    });
    let answer = search(&mut remote, params).await;
    assert_eq!(titles(&answer["msg_data"]["media"]), ["Track 99"]);
    let expected = json!({
        "search_query": "jazz", "media_content_id": radio, "media_filter_classes": ["music"],
    });
    assert_eq!(asked(&ha, SEARCH_SOURCE).await, expected);

    ha.answer_once(SEARCH, Answer::Result(json!({})));
    let answer = search(&mut remote, json!({"query": "nothing"})).await;
    assert_eq!(answer["msg_data"]["media"], json!([]));
    assert_eq!(answer["msg_data"]["pagination"]["count"], 0);

    assert_eq!(search(&mut remote, json!({})).await["code"], 400);
}

/// An integration gives numbers where Home Assistant expects texts.
#[tokio::test]
async fn an_item_with_numbers_is_browsed_and_found() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;
    let item = json!({
        "title": 1984, "media_class": "album", "media_content_type": 7, "media_content_id": 42,
        "can_play": true,
    });
    let expected = json!({
        "title": "1984", "media_class": "album", "media_type": "7", "media_id": "42", "can_play": true,
    });
    let library = json!({"title": "Library", "media_content_id": "root", "children": [&item]});
    ha.answer_once(BROWSE, Answer::Result(library));
    let answer = browse(&mut remote, json!({})).await;
    assert_eq!(answer["msg_data"]["media"]["items"], json!([expected]));
    ha.answer_once(SEARCH, Answer::Result(json!({"result": [item]})));
    let answer = search(&mut remote, json!({"query": "1984"})).await;
    assert_eq!(answer["msg_data"]["media"], json!([expected]), "{answer}");
}

#[tokio::test]
async fn what_cannot_be_browsed_is_an_error() {
    let ha = FakeHa::start().await;
    let (_driver, mut remote) = start(&ha, "idle", json!({})).await;
    // The answers of Home Assistant itself.
    assert_eq!(browse(&mut remote, json!({})).await["code"], 503);
    ha.set_media(
        PLAYER,
        MediaItem::new("Library", "directory", "library", "root"),
    );
    let answer = browse(&mut remote, json!({"media_id": "gone"})).await;
    assert_eq!(answer["code"], 404);
    let message = answer["msg_data"]["message"].as_str().expect("a text");
    assert!(message.contains("Media not found: gone"), "{message}");

    ha.answer_once(BROWSE, Answer::error("timeout", "too slow"));
    assert_eq!(browse(&mut remote, json!({})).await["code"], 500);
    let nameless =
        json!({"title": "Library", "media_content_id": "root", "children": [{"title": "A"}]});
    ha.answer_once(BROWSE, Answer::Result(nameless));
    assert_eq!(browse(&mut remote, json!({})).await["code"], 500);

    // One item without a title does not matter, nor does the title of the item itself.
    let item = |title: Value| json!({"title": title, "media_content_id": "1"});
    let children = [
        item(json!("A")),
        item(Value::Null),
        item(json!("")),
        item(json!("B")),
    ];
    let answer = json!({"title": null, "media_content_id": "42", "children": children});
    ha.answer_once(BROWSE, Answer::Result(answer));
    let answer = browse(&mut remote, json!({"media_id": "42"})).await;
    assert_eq!(answer["msg_data"]["media"]["title"], "42");
    assert_eq!(titles(&answer["msg_data"]["media"]["items"]), ["A", "B"]);
    assert_eq!(answer["msg_data"]["pagination"]["count"], 2);

    let unknown = json!({"entity_id": "media_player.other"});
    let answer = remote.request("browse_media", Some(unknown)).await;
    assert_eq!(answer.expect("an answer")["code"], 404);
}

#[tokio::test]
async fn a_lost_connection_ends_a_request_and_without_one_there_is_none() {
    let ha = FakeHa::start().await;
    ha.set_media(
        PLAYER,
        MediaItem::new("Library", "directory", "library", "root"),
    );
    let (driver, mut remote) = start(&ha, "idle", json!({})).await;
    ha.answer_once(BROWSE, Answer::Silence);
    let data = json!({"entity_id": PLAYER});
    let id = remote.send_request("browse_media", Some(data)).await;
    ha.expect_message(BROWSE).await;
    ha.refuse_connections(true);
    ha.drop_connections();
    let answer = remote.expect_response(id.expect("sent")).await;
    assert_eq!(answer.expect("an answer")["code"], 500);

    let gone = async {
        while driver.home_assistant.client().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let gone = tokio::time::timeout(Duration::from_secs(5), gone).await;
    gone.expect("no connection");
    assert_eq!(browse(&mut remote, json!({})).await["code"], 503);
    assert_eq!(
        search(&mut remote, json!({"query": "a"})).await["code"],
        503
    );

    ha.refuse_connections(false);
    driver.usable().await;
    assert_eq!(browse(&mut remote, json!({})).await["code"], 200);
}

/// The slowest test: the limit is 10 seconds.
#[tokio::test]
async fn an_answer_that_does_not_come_is_a_timeout_and_the_connection_stays() {
    let ha = FakeHa::start().await;
    ha.set_media(
        PLAYER,
        MediaItem::new("Library", "directory", "library", "root"),
    );
    ha.set_state(PLAYER, "idle", json!({}));
    let driver = Driver::start(&ha).await;
    let patient = TestRemote::builder(driver.address).timeout(Duration::from_secs(20));
    let mut remote = patient.connect().await.expect("connected");
    event(&mut remote, "connect").await;
    available(&mut remote).await;
    subscribe(&mut remote, &[PLAYER]).await;

    ha.hold(BROWSE);
    let data = json!({"entity_id": PLAYER});
    let id = remote.send_request("browse_media", Some(data)).await;
    let asked = Instant::now();
    ha.expect_message(BROWSE).await;
    // Everything else goes on meanwhile.
    ha.set_state(PLAYER, "playing", json!({}));
    assert_eq!(change(&mut remote).await, json!({"state": "PLAYING"}));
    let answer = remote.expect_response(id.expect("sent")).await;
    assert_eq!(answer.expect("an answer")["code"], 408);
    let time = asked.elapsed();
    let limit = Duration::from_secs(9)..Duration::from_secs(12);
    assert!(limit.contains(&time), "{time:?}");

    // The late answer is for nobody.
    ha.release(BROWSE);
    assert_eq!(browse(&mut remote, json!({})).await["code"], 200);
    tokio::time::sleep(QUIET).await;
    let record = ha.record();
    let ended = |activity: &Activity| matches!(activity, Activity::Ended(_));
    assert!(!record.iter().any(|entry| ended(&entry.activity)));
}
