// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The driver with a simulated Remote on one side and a simulated Home Assistant on the other.

// Not every test program uses all of it.
#![allow(dead_code)]

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fake_ha::{Activity, Answer, FakeHa};
use intg_hass::home_assistant::{ConnectionOptions, HomeAssistant};
use intg_hass::metadata;
use intg_hass::settings::{
    ConnectionSettings, Environment, Settings, SettingsStore, parse_address,
};
use serde_json::{Value, json};
use ucr_integration::Integration;
use ucr_integration_testing::TestRemote;

pub const TOKEN: &str = "test-token";
pub const SWITCH: &str = "switch.desk_lamp";
/// The request for the component.
pub const INFO: &str = "unfoldedcircle/info";
/// Long enough to see that nothing more happens, with the short delays of these tests.
pub const QUIET: Duration = Duration::from_millis(500);

/// A directory of a test, removed at its end.
pub struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("intg-hass-connection-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("a directory");
        Self(path)
    }

    /// What the Remote provides.
    pub fn provide(&self, token: &str) {
        std::fs::write(self.0.join("ws-ha-api"), token).expect("written");
    }

    pub fn provide_address(&self, address: &str) {
        std::fs::write(self.0.join("ws-ha-api-URL"), address).expect("written");
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// The settings the driver has stored, if it has.
    pub fn stored(&self) -> Option<Value> {
        let content = std::fs::read(self.0.join("settings.json")).ok()?;
        let file: Value = serde_json::from_slice(&content).expect("JSON");
        Some(file["hass"].clone())
    }

    /// Makes it impossible to store the settings: there is a directory with the name of the file.
    pub fn block_the_file(&self) {
        let path = self.0.join("settings.json");
        std::fs::create_dir_all(path.join("in the way")).expect("a directory");
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Driver {
    pub address: SocketAddr,
    pub home_assistant: HomeAssistant,
    pub tokens: Directory,
}

impl Driver {
    /// The driver with short delays, and a token in its settings.
    pub async fn start(ha: &FakeHa) -> Self {
        Self::with(ha, TOKEN, |_| {}).await
    }

    pub async fn with(
        ha: &FakeHa,
        token: &str,
        change: impl FnOnce(&mut ConnectionSettings),
    ) -> Self {
        let mut connection = ConnectionSettings::default();
        connection.reconnect.duration_ms = 100;
        connection.reconnect.duration_max_ms = 200;
        change(&mut connection);
        let settings = Settings {
            url: parse_address(&ha.url()).expect("an address"),
            token: token.to_owned(),
            connection,
        };
        let tokens = Directory::new();
        let home = tokens.path().display().to_string();
        let environment =
            Environment::read(|name| (name == "UC_TOKENS_HOME").then(|| home.clone()));
        let store = SettingsStore::new(tokens.path().join("settings.json"), environment);

        let driver = Integration::builder(metadata().expect("valid metadata"))
            .listen((Ipv4Addr::LOCALHOST, 0))
            .mdns(false);
        let options = ConnectionOptions::default();
        let started = intg_hass::start(driver, store, settings, options).await;
        let (integration, home_assistant) = started.expect("the driver starts");
        let address = integration.local_addr();
        tokio::spawn(integration.run());
        Self {
            address,
            home_assistant,
            tokens,
        }
    }

    /// A Remote that asks to connect when it has connected, as every Remote does.
    pub async fn remote(&self) -> TestRemote {
        let remote = TestRemote::connect(self.address).await;
        let mut remote = remote.expect("the Remote connects");
        event(&mut remote, "connect").await;
        remote
    }

    /// Waits until the connection can be used.
    pub async fn usable(&self) {
        let usable = async {
            while self.home_assistant.client().is_none() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let usable = tokio::time::timeout(Duration::from_secs(5), usable);
        usable.await.expect("a connection to Home Assistant");
    }
}

pub fn count(ha: &FakeHa, activity: &Activity) -> usize {
    let record = ha.record();
    record.iter().filter(|e| e.activity == *activity).count()
}

/// Holds the answer that there is no component until it is released. The simulation holds only messages
/// it knows, or whose answer is set.
pub fn hold_missing_component(ha: &FakeHa) {
    ha.answer_always(INFO, Answer::error("unknown_command", "Unknown command."));
    ha.hold(INFO);
}

pub async fn refused(ha: &FakeHa) {
    ha.expect("an attempt", |entry| entry.activity == Activity::Refused)
        .await;
}

pub async fn event(remote: &mut TestRemote, name: &str) {
    remote.send_event(name, None).await.expect("sent");
}

/// Waits until the driver has read everything the Remote has sent so far. The first answer comes after
/// the Remote has answered the questions of the driver, and the second after the driver has read that.
pub async fn handled(remote: &mut TestRemote) {
    for _ in 0..2 {
        let answer = remote.request("get_driver_version", None).await;
        answer.expect("an answer");
    }
}

pub async fn subscribe(remote: &mut TestRemote, entities: &[&str]) {
    let ids = json!({"entity_ids": entities});
    let answer = remote.request("subscribe_events", Some(ids)).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
}

pub async fn unsubscribe(remote: &mut TestRemote, entities: &[&str]) {
    let ids = json!({"entity_ids": entities});
    let answer = remote.request("unsubscribe_events", Some(ids)).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
}

/// Subscribes to all entities: the request names none.
pub async fn subscribe_to_all(remote: &mut TestRemote) {
    let answer = remote.request("subscribe_events", None).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
}

/// Waits for the subscription of the driver to these entities.
pub async fn subscription(ha: &FakeHa, entities: &[&str]) -> Value {
    let what = format!("the subscription to {entities:?}");
    let named = |message: &Value| message["entity_ids"] == json!(entities);
    let entry = ha.expect(&what, |entry| {
        entry.message("subscribe_entities").is_some_and(named)
    });
    let entry = entry.await;
    entry.message("subscribe_entities").cloned().expect("it")
}

pub fn switch_on() -> Option<Value> {
    command("switch", SWITCH, "on")
}

/// A command without parameters.
pub fn command(entity_type: &str, entity_id: &str, cmd_id: &str) -> Option<Value> {
    Some(json!({"entity_type": entity_type, "entity_id": entity_id, "cmd_id": cmd_id}))
}

/// Waits for this message about an entity, and passes over those about others.
pub async fn message(remote: &mut TestRemote, msg: &str, entity_id: &str) -> Value {
    let what = format!("{msg} of {entity_id}");
    let matches = |m: &Value| m["msg"] == msg && m["msg_data"]["entity_id"] == entity_id;
    let message = remote.expect(&what, matches).await;
    message.expect("the message")["msg_data"].clone()
}

/// The state of the switch in the next change.
pub async fn changed(remote: &mut TestRemote) -> Value {
    let change = remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    change["msg_data"]["attributes"]["state"].clone()
}

/// The available entities, sorted by their identifiers.
pub async fn available(remote: &mut TestRemote) -> Vec<Value> {
    let answer = remote.request("get_available_entities", None).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    let entities = answer["msg_data"]["available_entities"].as_array();
    let mut entities = entities.expect("a list").clone();
    entities.sort_by_key(|entity| entity["entity_id"].to_string());
    entities
}

/// The identifiers of the available entities.
pub async fn available_ids(remote: &mut TestRemote) -> Vec<String> {
    ids(&available(remote).await)
}

/// The identifiers and the states of the entities the Remote uses.
pub async fn states(remote: &mut TestRemote) -> Vec<(String, String)> {
    let answer = remote.request("get_entity_states", None).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    let entities = answer["msg_data"].as_array().expect("a list");
    let state = |entity: &Value| {
        let text = entity["attributes"]["state"].as_str();
        text.expect("a state").to_owned()
    };
    let mut states: Vec<_> = ids(entities)
        .into_iter()
        .zip(entities.iter().map(state))
        .collect();
    states.sort();
    states
}

fn ids(entities: &[Value]) -> Vec<String> {
    let ids = entities.iter().map(|entity| entity["entity_id"].as_str());
    ids.map(|id| id.expect("an identifier").to_owned())
        .collect()
}

/// A Remote with this host name, which it tells only if it has one.
pub async fn named_remote(driver: &Driver, name: Option<&str>) -> TestRemote {
    let builder = TestRemote::builder(driver.address).manual_answers();
    let mut remote = builder.connect().await.expect("connected");
    event(&mut remote, "connect").await;
    if let Some(name) = name {
        tell(&mut remote, name).await;
    }
    remote
}

/// Answers what the driver asks a Remote that has connected.
pub async fn tell(remote: &mut TestRemote, name: &str) {
    tell_in(remote, name, "en_US").await;
}

/// The same with the language of the Remote.
pub async fn tell_in(remote: &mut TestRemote, name: &str, language: &str) {
    for _ in 0..3 {
        let request = remote.expect("a request", |m| m["kind"] == "req").await;
        let request = request.expect("a request");
        let (msg, data) = match request["msg"].as_str() {
            Some("get_version") => {
                let versions =
                    json!({"api": "0.20.0", "core": "0.88.2", "os": "2.15.0", "ui": "1"});
                let mut data = json!({"model": "UCR2", "device_name": name, "hostname": name, "address": "x", "integrations": {}});
                let all = versions.as_object().expect("an object").clone();
                data.as_object_mut().expect("an object").extend(all);
                ("version", data)
            }
            Some("get_supported_entity_types") => {
                let types = json!([
                    "button",
                    "switch",
                    "sensor",
                    "number",
                    "voice_assistant",
                    "webview"
                ]);
                ("supported_entity_types", types)
            }
            _ => ("localization_cfg", json!({"language_code": language})),
        };
        respond(remote, &request, msg, &data).await;
    }
}

/// The Remote has another language now, which the driver learns when it asks to connect.
pub async fn change_language(remote: &mut TestRemote, language: &str) {
    event(remote, "connect").await;
    let asks = |message: &Value| message["msg"] == "get_localization_cfg";
    let request = remote.expect("the question for the language", asks).await;
    let data = json!({"language_code": language});
    let request = request.expect("a request");
    respond(remote, &request, "localization_cfg", &data).await;
}

async fn respond(remote: &mut TestRemote, request: &Value, msg: &str, data: &Value) {
    let answer =
        json!({"kind": "resp", "req_id": request["id"], "code": 200, "msg": msg, "msg_data": data});
    let sent = remote.send_text(&answer.to_string()).await;
    sent.expect("sent");
}

/// The messages about entities that arrive within the time: the message, the entity and its state.
pub async fn heard(remote: &mut TestRemote, time: Duration) -> Vec<String> {
    let mut heard = Vec::new();
    let end = tokio::time::Instant::now() + time;
    while let Ok(Ok(message)) = tokio::time::timeout_at(end, remote.next_message()).await {
        heard.extend(about_entity(&message));
    }
    heard
}

/// The same up to this message, which has to come. It is not among them.
pub async fn heard_before(remote: &mut TestRemote, last: &str) -> Vec<String> {
    let mut heard = Vec::new();
    loop {
        let message = remote.next_message().await;
        let message = message.unwrap_or_else(|error| panic!("no {last}: {error}, but {heard:?}"));
        match about_entity(&message) {
            Some(message) if message == last => return heard,
            message => heard.extend(message),
        }
    }
}

fn about_entity(message: &Value) -> Option<String> {
    let (msg, data) = (message["msg"].as_str()?, &message["msg_data"]);
    let state = &data["attributes"]["state"];
    let line = || format!("{msg} {} {state}", data["entity_id"]).replace('"', "");
    msg.starts_with("entity_").then(line)
}
