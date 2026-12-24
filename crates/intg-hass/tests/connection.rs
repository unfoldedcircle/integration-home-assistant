// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! When the driver connects to Home Assistant, and what a Remote sees of it: a simulated Remote on one
//! side of the driver, a simulated Home Assistant on the other.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fake_ha::{Activity, Answer, End, FakeHa};
use intg_hass::home_assistant::{ConnectionOptions, HomeAssistant};
use intg_hass::metadata;
use intg_hass::settings::{
    ConnectionSettings, Environment, Settings, SettingsStore, parse_address,
};
use serde_json::{Value, json};
use tokio::time::Instant;
use ucr_integration::Integration;
use ucr_integration::entity::{CommandError, EntityHandle, Switch, SwitchCommand, SwitchState};
use ucr_integration_testing::TestRemote;

const TOKEN: &str = "test-token";
const SWITCH: &str = "switch.desk_lamp";
/// Long enough to see that nothing more happens, with the short delays of these tests.
const QUIET: Duration = Duration::from_millis(500);

/// A directory of a test, removed at its end.
struct Directory(PathBuf);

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
    fn provide(&self, token: &str) {
        std::fs::write(self.0.join("ws-ha-api"), token).expect("written");
    }

    fn provide_address(&self, address: &str) {
        std::fs::write(self.0.join("ws-ha-api-URL"), address).expect("written");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Driver {
    address: SocketAddr,
    home_assistant: HomeAssistant,
    tokens: Directory,
}

impl Driver {
    /// The driver with short delays, and a token in its settings.
    async fn start(ha: &FakeHa) -> Self {
        Self::with(ha, TOKEN, |_| {}).await
    }

    async fn with(ha: &FakeHa, token: &str, change: impl FnOnce(&mut ConnectionSettings)) -> Self {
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

        let integration = Integration::builder(metadata().expect("valid metadata"))
            .listen((Ipv4Addr::LOCALHOST, 0))
            .mdns(false)
            .bind()
            .await
            .expect("the driver binds");
        let address = integration.local_addr();
        let options = ConnectionOptions::default();
        let home_assistant = HomeAssistant::start(&integration.handle(), store, settings, options)
            .await
            .expect("the driver runs");
        tokio::spawn(integration.run());
        Self {
            address,
            home_assistant,
            tokens,
        }
    }

    /// A Remote that asks to connect when it has connected, as every Remote does.
    async fn remote(&self) -> TestRemote {
        let remote = TestRemote::connect(self.address).await;
        let mut remote = remote.expect("the Remote connects");
        event(&mut remote, "connect").await;
        remote
    }

    /// Loads one switch, whose commands go to Home Assistant.
    async fn load_switch(&self) {
        let home_assistant = self.home_assistant.clone();
        let handler = move |_: EntityHandle<Switch>, _: SwitchCommand| {
            let client = home_assistant.client();
            async move {
                let missing = || CommandError::ServiceUnavailable("not connected".into());
                let client = client.ok_or_else(missing)?;
                let sent = client.call_service("switch", "turn_on", SWITCH, None).await;
                sent.map_err(|error| CommandError::Failed(error.to_string()))
            }
        };
        let mut list = self.home_assistant.hub().entity_list();
        let switch = Switch::entity(SWITCH, "Desk lamp").with_attributes(SwitchState::Off);
        list.put(switch, handler).expect("a valid switch");
        list.replace_all().await.expect("the driver runs");
    }

    /// Waits until the connection can be used.
    async fn usable(&self) {
        let usable = async {
            while self.home_assistant.client().is_none() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let usable = tokio::time::timeout(Duration::from_secs(5), usable);
        usable.await.expect("a connection to Home Assistant");
    }
}

fn count(ha: &FakeHa, activity: &Activity) -> usize {
    let record = ha.record();
    record.iter().filter(|e| e.activity == *activity).count()
}

async fn refused(ha: &FakeHa) {
    ha.expect("an attempt", |entry| entry.activity == Activity::Refused)
        .await;
}

async fn event(remote: &mut TestRemote, name: &str) {
    remote.send_event(name, None).await.expect("sent");
}

async fn subscribe(remote: &mut TestRemote) {
    let ids = json!({"entity_ids": [SWITCH]});
    let answer = remote.request("subscribe_events", Some(ids)).await;
    assert_eq!(answer.expect("an answer")["code"], 200);
}

fn switch_on() -> Option<Value> {
    Some(json!({"entity_type": "switch", "entity_id": SWITCH, "cmd_id": "on"}))
}

/// The state of the switch in the next change.
async fn changed(remote: &mut TestRemote) -> Value {
    let change = remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    change["msg_data"]["attributes"]["state"].clone()
}

#[tokio::test]
async fn the_driver_connects_when_a_remote_does_and_not_before() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.record(), []);

    let mut remote = driver.remote().await;
    driver.usable().await;

    assert_eq!(ha.messages("subscribe_events").len(), 2);
    // The state is the one of the driver, whatever the connection does.
    ha.refuse_connections(true);
    ha.drop_connections();
    refused(&ha).await;
    remote
        .send_request("get_device_state", None)
        .await
        .expect("sent");
    // The answers to the connect request and to this one.
    for _ in 0..2 {
        let state = remote.expect_event("device_state").await;
        assert_eq!(state.expect("an answer")["msg_data"]["state"], "CONNECTED");
    }
}

#[tokio::test]
async fn more_connect_requests_and_remotes_do_not_open_a_second_connection() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    event(&mut remote, "connect").await;
    event(&mut remote, "connect").await;
    driver.usable().await;
    event(&mut remote, "connect").await;
    let _second = driver.remote().await;
    tokio::time::sleep(QUIET).await;

    assert_eq!(count(&ha, &Activity::Opened), 1);
}

#[tokio::test]
async fn a_lost_connection_is_made_again_and_the_entities_are_unavailable_meanwhile() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    driver.load_switch().await;
    subscribe(&mut remote).await;
    ha.expect_client().await;

    ha.refuse_connections(true);
    ha.drop_connections();
    refused(&ha).await;
    assert_eq!(changed(&mut remote).await, "UNAVAILABLE");
    let answer = remote.request("entity_command", switch_on()).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 503);
    assert_eq!(answer["msg_data"]["code"], "DEVICE_UNREACHABLE");

    ha.refuse_connections(false);
    assert_eq!(changed(&mut remote).await, "OFF");
    // From the start again: authentication, then the subscription.
    ha.expect_client().await;
    assert_eq!(ha.messages("call_service"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_server_that_cannot_be_reached_is_tried_until_it_is_back() {
    let ha = FakeHa::start().await;
    ha.refuse_connections(true);
    // The limit of attempts has no effect.
    let driver = Driver::with(&ha, TOKEN, |c| c.reconnect.attempts = 2).await;
    let mut remote = driver.remote().await;
    for _ in 0..5 {
        refused(&ha).await;
    }
    let answer = remote.request("get_available_entities", None).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 503);
    assert_eq!(answer["msg_data"]["code"], "DEVICE_UNREACHABLE");

    ha.refuse_connections(false);
    driver.usable().await;
}

#[tokio::test]
async fn a_connection_that_does_not_last_is_followed_by_growing_delays() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |c| {
        c.reconnect.duration_ms = 200;
        c.reconnect.duration_max_ms = 10_000;
        c.reconnect.backoff_factor = 2.0;
    })
    .await;
    let _remote = driver.remote().await;
    let mut pauses = Vec::new();
    ha.expect_client().await;
    for _ in 0..3 {
        driver.usable().await;
        let lost = Instant::now();
        ha.drop_connections();
        ha.expect_client().await;
        pauses.push(lost.elapsed());
    }
    // Shortened by at most a fifth.
    for (pause, least) in pauses.iter().zip([160, 320, 640]) {
        assert!(*pause >= Duration::from_millis(least), "{pauses:?}");
    }
}

#[tokio::test]
async fn a_rejected_token_is_tried_again_only_when_a_remote_asks() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, "old", |_| {}).await;
    let mut remote = driver.remote().await;
    ha.expect("a rejection", |e| e.activity == Activity::Rejected)
        .await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(count(&ha, &Activity::Opened), 1);
    let answer = remote.request("get_available_entities", None).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 503);
    assert_eq!(answer["msg_data"]["code"], "DEVICE_UNAUTHORIZED");

    // With the token in effect at that moment.
    driver.tokens.provide(TOKEN);
    event(&mut remote, "connect").await;
    driver.usable().await;
    assert_eq!(count(&ha, &Activity::Opened), 2);
}

#[tokio::test]
async fn a_driver_without_a_token_connects_once_the_remote_provides_one() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, "", |_| {}).await;
    let mut remote = driver.remote().await;
    // At once, and not after the wait for a connection.
    let asked = Instant::now();
    let answer = remote.request("get_available_entities", None).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 503);
    assert!(asked.elapsed() < Duration::from_secs(1));
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.record(), []);

    driver.tokens.provide(TOKEN);
    event(&mut remote, "connect").await;
    driver.usable().await;
}

#[tokio::test]
async fn a_new_token_is_used_after_a_standby_and_not_by_a_retry() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    ha.expect_client().await;

    driver.tokens.provide("new");
    ha.drop_connections();
    ha.expect_client().await;
    driver.usable().await;

    ha.change_token("new");
    event(&mut remote, "enter_standby").await;
    ha.expect("a close", |e| {
        e.activity == Activity::Ended(End::ByClient(Some(1000)))
    })
    .await;
    event(&mut remote, "exit_standby").await;
    ha.expect_client().await;
    assert_eq!(count(&ha, &Activity::Rejected), 0);
}

/// Lets the Remote leave with the first event and come back with the second one, while the driver
/// waits for its next attempt.
async fn leave_between_two_attempts(ha: &FakeHa, remote: &mut TestRemote, events: [&str; 2]) {
    refused(ha).await;
    // The attempt is over, and the next one is at least 1.6 seconds away.
    tokio::time::sleep(Duration::from_millis(100)).await;
    event(remote, events[0]).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    event(remote, events[1]).await;
}

const SLOW_RETRY: fn(&mut ConnectionSettings) = |c| {
    c.reconnect.duration_ms = 2000;
    c.reconnect.duration_max_ms = 2000;
};

#[tokio::test]
async fn a_new_token_is_used_after_a_standby_between_two_attempts() {
    let ha = FakeHa::start().await;
    ha.refuse_connections(true);
    let driver = Driver::with(&ha, "old", SLOW_RETRY).await;
    let mut remote = driver.remote().await;
    driver.tokens.provide(TOKEN);
    let events = ["enter_standby", "exit_standby"];
    let served = async {
        leave_between_two_attempts(&ha, &mut remote, events).await;
    };
    let back = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        ha.refuse_connections(false);
    };
    tokio::join!(served, back);
    driver.usable().await;
    assert_eq!(count(&ha, &Activity::Rejected), 0);
}

#[tokio::test]
async fn a_new_address_is_used_after_a_standby_or_a_disconnect_between_two_attempts() {
    for events in [["enter_standby", "exit_standby"], ["disconnect", "connect"]] {
        let (old, new) = (FakeHa::start().await, FakeHa::start().await);
        old.refuse_connections(true);
        let driver = Driver::with(&old, TOKEN, SLOW_RETRY).await;
        let mut remote = driver.remote().await;
        driver.tokens.provide_address(&new.url());
        leave_between_two_attempts(&old, &mut remote, events).await;
        new.expect_client().await;
        assert_eq!(count(&old, &Activity::Refused), 1);
    }
}

#[tokio::test]
async fn an_unreadable_message_closes_the_connection_and_the_driver_connects_again() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let _remote = driver.remote().await;
    driver.usable().await;
    ha.expect_client().await;

    ha.send_text("no json");
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1007)));
    ha.expect_client().await;
    driver.usable().await;
}

#[tokio::test]
async fn a_message_above_the_limit_ends_the_connection_and_the_driver_connects_again() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |c| c.max_frame_size_kb = 1).await;
    let _remote = driver.remote().await;
    driver.usable().await;
    ha.expect_client().await;

    ha.send_in_two_frames(700);
    ha.expect_client().await;
    driver.usable().await;
}

#[tokio::test]
async fn a_refused_subscription_is_tried_again() {
    let ha = FakeHa::start().await;
    ha.answer_once("subscribe_events", Answer::error("unknown_error", "no"));
    let driver = Driver::start(&ha).await;
    let _remote = driver.remote().await;
    driver.usable().await;
    assert_eq!(count(&ha, &Activity::Authenticated), 2);
}

#[tokio::test]
async fn an_unanswered_heartbeat_ends_the_connection_and_the_driver_connects_again() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |c| {
        c.heartbeat.interval_sec = 1;
        c.heartbeat.timeout_sec = 1;
    })
    .await;
    let _remote = driver.remote().await;
    driver.usable().await;
    ha.expect_client().await;

    ha.hold("ping");
    ha.expect_client().await;
}

#[tokio::test]
async fn a_disconnect_request_closes_the_connection_until_the_next_connect_request() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;

    event(&mut remote, "disconnect").await;
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
    tokio::time::sleep(QUIET).await;
    assert_eq!(count(&ha, &Activity::Opened), 1);
    assert!(driver.home_assistant.client().is_none());

    event(&mut remote, "connect").await;
    driver.usable().await;
}

#[tokio::test]
async fn a_disconnect_request_ends_the_attempts() {
    let ha = FakeHa::start().await;
    ha.refuse_connections(true);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    refused(&ha).await;
    refused(&ha).await;

    event(&mut remote, "disconnect").await;
    // The request is handled once the driver answers the next one.
    let answer = remote.request("get_driver_version", None).await;
    answer.expect("an answer");
    tokio::time::sleep(Duration::from_millis(50)).await;
    let before = count(&ha, &Activity::Refused);
    tokio::time::sleep(QUIET).await;
    assert_eq!(count(&ha, &Activity::Refused), before);
}

#[tokio::test]
async fn a_standby_disconnects_whatever_the_setting_says_and_the_wake_up_connects() {
    let ha = FakeHa::start().await;
    let driver = Driver::with(&ha, TOKEN, |c| c.disconnect_in_standby = false).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    ha.expect_client().await;

    event(&mut remote, "enter_standby").await;
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
    event(&mut remote, "exit_standby").await;
    ha.expect_client().await;
    driver.usable().await;
    assert_eq!(count(&ha, &Activity::Opened), 2);
}

#[tokio::test]
async fn the_connection_stays_while_another_remote_is_awake() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut first = driver.remote().await;
    let second = driver.remote().await;
    driver.usable().await;

    event(&mut first, "enter_standby").await;
    tokio::time::sleep(QUIET).await;
    assert!(driver.home_assistant.client().is_some());

    // The last one leaves without a word.
    second.close().await;
    assert_eq!(ha.expect_end().await, End::ByClient(Some(1000)));
    assert_eq!(count(&ha, &Activity::Opened), 1);
}

#[tokio::test]
async fn the_command_that_wakes_the_remote_waits_for_the_connection() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    driver.load_switch().await;
    ha.expect_client().await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;

    // The connection is open, and not usable before the subscription is confirmed.
    ha.hold("subscribe_events");
    event(&mut remote, "exit_standby").await;
    ha.expect_client().await;
    let command = remote.send_request("entity_command", switch_on()).await;
    let command = command.expect("sent");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ha.messages("call_service"), Vec::<Value>::new());

    ha.release("subscribe_events");
    let answer = remote.expect_response(command).await.expect("an answer");
    assert_eq!(answer["code"], 200, "{answer}");
    ha.expect_message("call_service").await;
}

#[tokio::test]
async fn a_command_is_refused_when_the_connection_takes_too_long() {
    let ha = FakeHa::start().await;
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    driver.usable().await;
    driver.load_switch().await;
    ha.expect_client().await;
    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;

    ha.hold("subscribe_events");
    event(&mut remote, "exit_standby").await;
    ha.expect_client().await;
    let sent = Instant::now();
    let answer = remote.request("entity_command", switch_on()).await;
    let answer = answer.expect("an answer");
    assert_eq!(answer["code"], 503, "{answer}");
    let waited = sent.elapsed();
    assert!(waited > Duration::from_secs(1) && waited < Duration::from_secs(2));

    // It is not sent later.
    ha.release("subscribe_events");
    driver.usable().await;
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("call_service"), Vec::<Value>::new());
}
