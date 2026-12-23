// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The released driver between a test Remote and the simulation.
//!
//! This driver is in use with real servers. If it behaves here as its specifications say, the
//! simulation is right in what the driver needs. The tests cover what it does with Home Assistant, not
//! every conversion.

use std::net::{SocketAddr, TcpListener};
use std::time::Duration;

use actix::Actor;
use actix_web::{App, HttpServer, web};
use fake_ha::{Activity, End, FakeHa, MediaItem, Pipeline, RegistryEntry, Stage, VoiceScript};
use serde_json::{Value, json};
use uc_intg_hass::Controller;
use uc_intg_hass::configuration::{Settings, WebSocketSettings, get_driver_metadata};
use ucr_integration_testing::TestRemote;

/// Starts the driver for this Home Assistant, on a thread of its own as it needs its own runtime.
/// The thread ends with the process.
fn start_driver(ha: &FakeHa, token: &str) -> SocketAddr {
    let mut settings = Settings::default();
    settings.hass.set_url(ha.url().parse().expect("a URL"));
    settings.hass.set_token(token);
    settings.hass.reconnect.duration = Duration::from_millis(50);
    settings.hass.reconnect.duration_max = Duration::from_millis(200);
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("the address of the listener");
    std::thread::spawn(move || {
        actix_web::rt::System::new().block_on(async move {
            let metadata = get_driver_metadata().expect("the metadata of the driver");
            let controller = web::Data::new(Controller::new(settings, metadata).start());
            HttpServer::new(move || {
                App::new()
                    .app_data(web::Data::new(WebSocketSettings::default()))
                    .app_data(controller.clone())
                    .service(uc_intg_hass::server::ws_index)
            })
            .workers(1)
            .listen(listener)
            .expect("a server on the port")
            .run()
            .await
        })
    });
    address
}

/// A Remote whose driver is connected to this Home Assistant.
async fn connected(ha: &FakeHa) -> TestRemote {
    let mut remote = remote(start_driver(ha, FakeHa::TOKEN)).await;
    send(&mut remote, "connect").await;
    wait_for_state(&mut remote, "CONNECTED").await;
    remote
}

async fn remote(driver: SocketAddr) -> TestRemote {
    let builder = TestRemote::builder(driver).timeout(Duration::from_secs(5));
    let mut remote = builder.connect().await.expect("a connected Remote");
    // The test Remote tells its name while it waits for an answer.
    for _ in 0..2 {
        request(&mut remote, "get_driver_version", Value::Null).await;
    }
    remote
}

async fn send(remote: &mut TestRemote, event: &str) {
    let sent = remote.send_event(event, None).await;
    sent.expect("an open connection");
}

async fn wait_for_state(remote: &mut TestRemote, state: &str) {
    let reached = remote
        .expect(state, |message| {
            message["msg"] == "device_state" && message["msg_data"]["state"] == state
        })
        .await;
    reached.expect("the state");
}

/// Sends a request that succeeds, and returns the content of the answer.
async fn request(remote: &mut TestRemote, kind: &str, data: Value) -> Value {
    let data = (!data.is_null()).then_some(data);
    let mut answer = remote.request(kind, data).await.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    answer["msg_data"].take()
}

async fn entity_change(remote: &mut TestRemote) -> Value {
    let event = remote.expect_event("entity_change").await;
    event.expect("a change of an entity")["msg_data"].take()
}

fn with_id<'a>(entities: &'a Value, id: &str) -> &'a Value {
    let entities = entities.as_array().expect("a list of entities");
    let entity = entities.iter().find(|entity| entity["entity_id"] == id);
    entity.unwrap_or_else(|| panic!("{id} is not in {entities:?}"))
}

fn ids(entities: &Value) -> Vec<&str> {
    let entities = entities.as_array().expect("a list of entities").iter();
    let ids = entities.map(|entity| entity["entity_id"].as_str().expect("an identifier"));
    let mut ids: Vec<&str> = ids.collect();
    ids.sort_unstable();
    ids
}

// The connection

#[tokio::test(flavor = "multi_thread")]
async fn it_connects_and_subscribes_to_state_changes() {
    let ha = FakeHa::start().await;
    let _remote = connected(&ha).await;
    ha.expect_client().await;
    let subscription = ha.expect_message("subscribe_events").await;
    assert_eq!(subscription["event_type"], "state_changed");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rejected_token_is_an_error_and_not_tried_again() {
    let ha = FakeHa::start().await;
    let mut remote = remote(start_driver(&ha, "wrong")).await;
    send(&mut remote, "connect").await;
    wait_for_state(&mut remote, "ERROR").await;
    let rejected = |entry: &fake_ha::Entry| entry.activity == Activity::Rejected;
    ha.expect("a wrong token", rejected).await;
    ha.expect_end().await;
    // Longer than the longest delay between two attempts.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let record = ha.record();
    let opened = record.iter().filter(|e| e.activity == Activity::Opened);
    assert_eq!(opened.count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_is_opened_again() {
    let ha = FakeHa::start().await;
    let mut remote = connected(&ha).await;
    assert_eq!(ha.expect_client().await, 1);
    ha.drop_connections();
    wait_for_state(&mut remote, "CONNECTING").await;
    wait_for_state(&mut remote, "CONNECTED").await;
    assert_eq!(ha.expect_client().await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn it_disconnects_in_standby_and_connects_at_wake_up() {
    let ha = FakeHa::start().await;
    let mut remote = connected(&ha).await;
    ha.expect_client().await;
    send(&mut remote, "enter_standby").await;
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
    send(&mut remote, "exit_standby").await;
    assert_eq!(ha.expect_client().await, 2);
    ha.set_state("light.kitchen", "on", json!({}));
    wait_for_state(&mut remote, "CONNECTED").await;
    let entities = request(&mut remote, "get_available_entities", Value::Null).await;
    assert_eq!(ids(&entities["available_entities"]), ["light.kitchen"]);
}

// Entities without the component

#[tokio::test(flavor = "multi_thread")]
async fn it_offers_the_entities_and_passes_on_states_and_commands() {
    let ha = FakeHa::start().await;
    ha.set_state(
        "light.kitchen",
        "on",
        json!({
            "friendly_name": "Kitchen",
            "brightness": 120,
            "supported_color_modes": ["brightness"],
        }),
    );
    ha.set_state("switch.pump", "off", json!({"friendly_name": "Pump"}));
    // Not a type of entity the Remote knows.
    ha.set_state("weather.home", "sunny", json!({}));
    let mut remote = connected(&ha).await;

    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    let offered = &offered["available_entities"];
    assert_eq!(ids(offered), ["light.kitchen", "switch.pump"]);
    let light = with_id(offered, "light.kitchen");
    assert_eq!(light["name"], json!({"en": "Kitchen"}));
    assert_eq!(light["features"], json!(["toggle", "dim"]));

    let wanted = json!({"entity_ids": ["light.kitchen"]});
    request(&mut remote, "subscribe_events", wanted).await;
    let states = request(&mut remote, "get_entity_states", Value::Null).await;
    let light = &with_id(&states, "light.kitchen")["attributes"];
    assert_eq!(light, &json!({"state": "ON", "brightness": 120}));

    ha.set_state("light.kitchen", "off", json!({}));
    let change = entity_change(&mut remote).await;
    assert_eq!(change["entity_id"], "light.kitchen");
    assert_eq!(change["attributes"]["state"], "OFF");
    // Not in its specifications: the Remote also gets what it did not subscribe to (D-EC-11).
    ha.set_state("switch.pump", "on", json!({}));
    let change = entity_change(&mut remote).await;
    assert_eq!(change["entity_id"], "switch.pump");

    let command = json!({
        "entity_type": "light",
        "entity_id": "light.kitchen",
        "cmd_id": "on",
        "params": {"brightness": 60},
    });
    request(&mut remote, "entity_command", command).await;
    let call = ha.expect_message("call_service").await;
    assert_eq!(call["domain"], "light");
    assert_eq!(call["service"], "turn_on");
    assert_eq!(call["target"], json!({"entity_id": "light.kitchen"}));
    assert_eq!(call["service_data"], json!({"brightness": 60}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sensor_has_its_precision_and_a_translated_state() {
    let ha = FakeHa::start().await;
    let temperature = json!({"unit_of_measurement": "°C", "device_class": "temperature"});
    ha.set_state("sensor.outside", "21.4567", temperature);
    ha.set_state("sensor.washer", "cotton", json!({"device_class": "enum"}));
    ha.register(&RegistryEntry::new("sensor.outside", "zha").precision(1));
    ha.register(&RegistryEntry::new("sensor.washer", "miele").translation_key("program"));
    let key = "component.miele.entity.sensor.program.state.cotton";
    ha.translate("en", key, "Cotton wash");
    let mut remote = connected(&ha).await;

    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    let offered = &offered["available_entities"];
    let outside = with_id(offered, "sensor.outside");
    assert_eq!(outside["options"]["decimals"], 1);
    let washer = with_id(offered, "sensor.washer");
    assert_eq!(washer["attributes"]["value"], "Cotton wash");
}

// With the component

#[tokio::test(flavor = "multi_thread")]
async fn with_the_component_it_subscribes_under_the_name_of_the_remote() {
    let ha = FakeHa::builder().component().start().await;
    ha.add_remote("test-remote", &["switch.pump"]);
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_state("light.garden", "on", json!({}));
    ha.set_state("switch.pump", "off", json!({}));
    let mut remote = connected(&ha).await;
    let wanted = json!({"entity_ids": ["light.kitchen"]});
    request(&mut remote, "subscribe_events", wanted).await;
    let subscribed = ha
        .expect("a subscription of the light", |entry| {
            entry
                .message("unfoldedcircle/event/entities/subscribe")
                .is_some_and(|message| message["data"]["entities"] == json!(["light.kitchen"]))
        })
        .await;
    let Activity::Message(subscribed) = subscribed.activity else {
        panic!("a message");
    };
    assert_eq!(subscribed["data"]["client_id"], "test-remote");

    // Asked for after the subscription: the listed and the chosen entities, no others.
    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    let offered = ids(&offered["available_entities"]).join(" ");
    assert_eq!(offered, "light.kitchen switch.pump");

    ha.set_state("light.kitchen", "off", json!({}));
    let change = entity_change(&mut remote).await;
    assert_eq!(change["entity_id"], "light.kitchen");
    assert_eq!(change["attributes"]["state"], "OFF");
    assert!(ha.messages("subscribe_events").is_empty());
    assert!(ha.messages("get_states").is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn entities_chosen_in_home_assistant_are_offered_once() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_state("light.garden", "on", json!({}));
    let mut remote = connected(&ha).await;
    // With it, the driver renews the subscription for the choice.
    let wanted = json!({"entity_ids": ["light.kitchen"]});
    request(&mut remote, "subscribe_events", wanted).await;
    ha.expect("a subscription of the light", |entry| {
        entry
            .message("unfoldedcircle/event/entities/subscribe")
            .is_some_and(|message| message["data"]["entities"] == json!(["light.kitchen"]))
    })
    .await;

    ha.choose_entities("test-remote", &["light.garden"]);
    // The driver handles its events in order: this one shows that it has the choice.
    ha.set_state("light.kitchen", "off", json!({}));
    entity_change(&mut remote).await;
    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    assert_eq!(ids(&offered["available_entities"]), ["light.garden"]);
    assert!(ha.messages("unfoldedcircle/entities/states").is_empty());

    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    let both = ["light.garden", "light.kitchen"];
    assert_eq!(ids(&offered["available_entities"]), both);
}

// Media

#[tokio::test(flavor = "multi_thread")]
async fn it_browses_and_searches_media() {
    let ha = FakeHa::start().await;
    let player = "media_player.hall";
    ha.set_state(player, "idle", json!({}));
    let song = MediaItem::new("Song", "track", "music", "song/1").playable();
    let album = MediaItem::new("Album", "album", "album", "album/1").children(vec![song.clone()]);
    let library = MediaItem::new("Library", "directory", "library", "").children(vec![album]);
    ha.set_media(player, library);
    ha.set_found(player, vec![song]);
    let mut remote = connected(&ha).await;

    let root = request(&mut remote, "browse_media", json!({"entity_id": player})).await;
    assert_eq!(root["media"]["title"], "Library");
    let album = &root["media"]["items"][0];
    assert_eq!(album["title"], "Album");
    let next = json!({
        "entity_id": player,
        "media_id": album["media_id"],
        "media_type": album["media_type"],
    });
    let album = request(&mut remote, "browse_media", next).await;
    assert_eq!(album["media"]["items"][0]["title"], "Song");

    let query = json!({"entity_id": player, "query": "so"});
    let found = request(&mut remote, "search_media", query).await;
    assert_eq!(found["media"][0]["title"], "Song");

    let unknown = json!({"entity_id": player, "media_id": "gone", "media_type": "album"});
    let refused = remote.request("browse_media", Some(unknown)).await;
    assert_ne!(refused.expect("an answer")["code"], 200);
}

// Voice

/// How the speech ends.
enum SpeechEnd {
    /// Home Assistant hears the silence, and the Remote is still sending.
    Silence,
    /// The user releases the button before that.
    Button,
}

/// Speaks, and returns the types and the contents of the events up to the last one.
async fn speak(remote: &mut TestRemote, ha: &FakeHa, end: SpeechEnd) -> Vec<(String, Value)> {
    let session = 7;
    let command = json!({
        "entity_type": "voice_assistant",
        "entity_id": "assist",
        "cmd_id": "voice_start",
        "params": {"session_id": session, "speech_response": true, "timeout": 15},
    });
    request(remote, "entity_command", command).await;
    let mut events = vec![assistant_event(remote).await];
    assert_eq!(events[0].0, "ready");

    let audio = [[1; 640], [2; 640]];
    let begun = remote.voice_begin(session, 1, 16000, "I16").await;
    begun.expect("an open connection");
    for samples in &audio {
        let sent = remote.voice_data(session, samples).await;
        sent.expect("an open connection");
    }
    if matches!(end, SpeechEnd::Silence) {
        let last = |entry: &fake_ha::Entry| matches!(entry.activity, Activity::Binary { .. });
        for _ in &audio {
            ha.expect("the audio", last).await;
        }
        ha.end_speech();
    } else {
        let ended = remote.voice_end(session).await;
        ended.expect("an open connection");
    }
    while events.last().is_none_or(|(kind, _)| kind != "finished") {
        events.push(assistant_event(remote).await);
    }
    assert_eq!(ha.runs()[0].audio, audio.concat());
    events
}

async fn assistant_event(remote: &mut TestRemote) -> (String, Value) {
    let event = remote.expect_event("assistant_event").await;
    let mut event = event.expect("an event of the voice session");
    let kind = event["msg_data"]["type"].as_str().expect("a type");
    (kind.to_owned(), event["msg_data"]["data"].take())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_session_ends_with_the_spoken_answer() {
    let ha = FakeHa::start().await;
    ha.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    let mut remote = connected(&ha).await;
    let offered = request(&mut remote, "get_available_entities", Value::Null).await;
    let assist = with_id(&offered["available_entities"], "assist");
    assert_eq!(assist["options"]["preferred_profile"], "p1");

    let events = speak(&mut remote, &ha, SpeechEnd::Silence).await;
    let run = ha.expect_message("assist_pipeline/run").await;
    assert_eq!(run["end_stage"], "tts");
    assert_eq!(run["input"], json!({"sample_rate": 16000}));
    // The driver completes the address.
    let server = ha.url().replace("ws://", "http://");
    let speech = server.replace("/api/websocket", "/api/tts_proxy/fake.mp3");
    let expected = [
        ("ready", Value::Null),
        ("stt_response", json!({"text": "turn on the kitchen light"})),
        (
            "text_response",
            json!({"success": true, "text": "Turned on the light"}),
        ),
        (
            "speech_response",
            json!({"url": speech, "mime_type": "audio/mpeg"}),
        ),
        ("finished", Value::Null),
    ];
    let expected = expected.map(|(kind, data)| (kind.to_owned(), data));
    assert_eq!(events, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_session_that_fails_says_why() {
    let ha = FakeHa::start().await;
    ha.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    ha.set_voice(VoiceScript {
        failure: Some((
            Stage::Stt,
            "stt-no-text-recognized".into(),
            "No text recognized".into(),
        )),
        ..VoiceScript::default()
    });
    let mut remote = connected(&ha).await;
    let events = speak(&mut remote, &ha, SpeechEnd::Button).await;
    let kinds: Vec<&str> = events.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["ready", "error", "finished"]);
    let failure = json!({"code": "NO_TEXT_RECOGNIZED", "message": "No text recognized"});
    assert_eq!(events[1].1, failure);
}
