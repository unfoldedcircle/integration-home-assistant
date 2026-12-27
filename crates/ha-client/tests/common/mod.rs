// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the tests of the client against the simulated Home Assistant have in common.

// Each test binary uses a part of it.
#![allow(dead_code)]

use std::time::Duration;

use fake_ha::FakeHa;
use ha_client::{AccessToken, Config, EndReason, Event, Events, HaClient, Heartbeat};

/// For what has to happen. Only a failing test waits that long.
pub const LIMIT: Duration = Duration::from_secs(5);

pub fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// The settings for a connection to this server, without a heartbeat.
pub fn config(ha: &FakeHa) -> Config {
    Config {
        url: ha.url(),
        token: AccessToken::new(FakeHa::TOKEN),
        connect_timeout: LIMIT,
        max_message_size: 5120 * 1024,
        accept_invalid_certs: false,
        heartbeat: Heartbeat::Off,
        remote_name: "remote-kitchen".to_owned(),
        subscribed_entities: vec!["light.kitchen".to_owned()].into(),
        driver_version: "1.2.3".to_owned(),
        trace_incoming: false,
        login_only: false,
        trace_outgoing: false,
    }
}

pub fn connect(config: Config) -> (HaClient, Events) {
    ha_client::connect(config).expect("valid settings")
}

/// Connects, and reads the events up to the one that says that the connection is usable. Without
/// the component, also the first states.
pub async fn ready(config: Config) -> (HaClient, Events) {
    let (client, mut events) = connect(config);
    let first = next(&mut events).await;
    assert!(matches!(first, Event::Authenticated { .. }), "{first:?}");
    let second = next(&mut events).await;
    let Event::Ready { component } = second else {
        panic!("not ready: {second:?}");
    };
    if !component {
        let third = next(&mut events).await;
        assert!(matches!(third, Event::FirstStates { .. }), "{third:?}");
    }
    (client, events)
}

/// The next event.
pub async fn next(events: &mut Events) -> Event {
    let event = tokio::time::timeout(LIMIT, events.recv()).await;
    event.expect("an event in time").expect("no end")
}

/// Reads events until the connection is over, and returns the reason. Nothing follows it.
pub async fn end(events: &mut Events) -> EndReason {
    loop {
        if let Event::Ended(reason) = next(events).await {
            assert_eq!(events.recv().await, None);
            return reason;
        }
    }
}

/// Waits until the task of the client is gone.
pub async fn closed(client: &HaClient) {
    let closed = tokio::time::timeout(LIMIT, client.closed()).await;
    closed.expect("closed in time");
}
