// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the client logs. In a test binary of its own, since the subscriber counts for the process:
//! one for a single thread can miss an event another thread was the first to log.

mod common;

use std::fmt::{Debug, Write};
use std::sync::{Arc, Mutex, OnceLock};

use common::{LIMIT, closed, config, end, ms, ready};
use fake_ha::{Entry, FakeHa};
use ha_client::{Config, EndReason, Fields, RequestError};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Metadata, Subscriber, span};

/// Keeps every event of the process, with its level and target.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<(Level, String)>>>);

struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        write!(self.0, " {field}={value:?}").expect("a text takes everything");
    }
}

impl Subscriber for Log {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, attributes: &span::Attributes<'_>) -> span::Id {
        let mut text = Text("span".to_owned());
        attributes.record(&mut text);
        let mut log = self.0.lock().expect("not poisoned");
        log.push((*attributes.metadata().level(), text.0));
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut text = Text(event.metadata().target().to_owned());
        event.record(&mut text);
        let mut log = self.0.lock().expect("not poisoned");
        log.push((*event.metadata().level(), text.0));
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

/// The log of all tests of this binary.
fn installed() -> Log {
    static LOG: OnceLock<Log> = OnceLock::new();
    let install = || {
        let log = Log::default();
        tracing::subscriber::set_global_default(log.clone()).expect("the only one");
        log
    };
    LOG.get_or_init(install).clone()
}

#[tokio::test]
async fn the_client_logs_every_message_and_no_token() {
    let log = installed();
    let ha = FakeHa::start().await;
    let (client, mut events) = ready(Config {
        url: format!("{}?token={}", ha.url(), FakeHa::TOKEN),
        trace_incoming: true,
        trace_outgoing: true,
        ..config(&ha)
    })
    .await;
    client.send_audio(1, &[5, 6]).await.expect("sent");
    client.close();
    assert_eq!(end(&mut events).await, EndReason::Closed);
    closed(&client).await;

    let log = log.0.lock().expect("not poisoned");
    let debug = |text: &str| {
        let text = format!("ha_client::client message={text}");
        log.iter().any(|line| *line == (Level::DEBUG, text.clone()))
    };
    assert!(debug("<- auth"), "{log:#?}");
    assert!(debug(r#"<- {"id":1,"type":"unfoldedcircle/info"}"#));
    assert!(debug("<- binary, 3 bytes"));
    let received = |(_, line): &(Level, String)| line.contains(r#""type":"auth_ok""#);
    assert!(log.iter().any(received), "{log:#?}");
    let secret = |(_, line): &&(Level, String)| line.contains(FakeHa::TOKEN);
    assert_eq!(log.iter().find(secret), None);
}

#[tokio::test]
async fn a_service_call_that_would_arrive_late_is_dropped_with_a_warning_without_its_data() {
    const CALLS: usize = 40;
    const DISPLAY_LIST: &str = "config/entity_registry/list_for_display";
    let log = installed();
    let ha = FakeHa::start().await;
    let (client, _events) = ready(config(&ha)).await;
    ha.go_silent(true);
    // Together more than the operating system takes for a connection.
    let data = Fields::from_iter([("pad".to_owned(), "x".repeat(1024 * 1024).into())]);
    for _ in 0..CALLS {
        let call = client.call_service("light", "turn_on", "light.kitchen", Some(data.clone()));
        call.await.expect("queued");
    }
    // Waits in the queue behind the calls, and longer than they may.
    let result = client.request(DISPLAY_LIST, Fields::new(), ms(5500));
    assert_eq!(result.await, Err(RequestError::Timeout));

    ha.go_silent(false);
    let call = client.call_service("light", "turn_off", "light.kitchen", None);
    call.await.expect("queued");
    let later = |entry: &Entry| {
        let message = entry.message("call_service");
        message.is_some_and(|message| message["service"] == "turn_off")
    };
    ha.expect("the later call", later).await;
    let arrived = ha.messages("call_service").len() - 1;
    assert!(arrived < CALLS, "all {arrived} calls arrived");
    // A request is not dropped for its age, and the connection is still there.
    assert_eq!(ha.messages(DISPLAY_LIST).len(), 1);
    let result = client.request(DISPLAY_LIST, Fields::new(), LIMIT).await;
    assert!(result.is_ok(), "{result:?}");

    let log = log.0.lock().expect("not poisoned");
    let warnings = log.iter().filter(|(level, _)| *level == Level::WARN);
    let warnings: Vec<&str> = warnings.map(|(_, text)| text.as_str()).collect();
    assert_eq!(warnings.len(), CALLS - arrived);
    for warning in warnings {
        assert!(warning.contains("light.turn_on for light.kitchen"));
        assert!(!warning.contains("xxx"));
    }
    // Without the switch for the content, the type of each sent message is logged.
    let typed = "ha_client::client message=<- call_service".to_owned();
    assert!(log.contains(&(Level::DEBUG, typed)));
}
