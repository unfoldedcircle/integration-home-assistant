// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Whole connections, as texts in and out, with a given clock.

use std::io;

use super::*;
use crate::Loss;
use crate::config::tests::config;

pub(super) const KEY: Key = Key::new(1);
/// Before anything else is due on a connection, so that a test sees whose deadline counts.
const LIMIT: Duration = Duration::from_secs(3);

pub(super) fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// What the machine did, with the messages as JSON.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Did {
    Send(Value),
    SendAudio(Vec<u8>),
    Close(u16, &'static str),
    Resolve(Ticket, Result<Value, RequestError>),
    Emit(Event),
    End(EndReason),
}

/// A machine with a transport and an owner that write down what they get.
pub(super) struct Run {
    machine: Machine,
    pub(super) now: Instant,
    /// Whether the transport writes what it gets at once.
    pub(super) writes: bool,
    did: Vec<Did>,
    last_ticket: Ticket,
}

impl Run {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            machine: Machine::new(config),
            now: Instant::now(),
            writes: true,
            did: Vec::new(),
            last_ticket: 0,
        }
    }

    /// A connection on which `auth_ok` has just arrived.
    pub(super) fn authenticated(config: &Config) -> Self {
        let mut run = Self::new(config);
        run.input(Input::Opened);
        run.text(json!({"type": "auth_required", "ha_version": "2026.12.3"}));
        run.text(json!({"type": "auth_ok", "ha_version": "2026.12.3"}));
        run
    }

    /// A usable connection without the component. What was done so far is forgotten.
    pub(super) fn ready(config: &Config) -> Self {
        let mut run = Self::authenticated(config);
        run.refuse(1);
        run.accept(2);
        run.accept(3);
        run.event(2, json!({"a": {"light.kitchen": {"s": "off", "a": {}}}}));
        run.did();
        run
    }

    pub(super) fn input(&mut self, input: Input) {
        let mut inputs = vec![input];
        while let Some(input) = inputs.pop() {
            for output in self.machine.handle(input, self.now) {
                self.did.push(match output {
                    Output::Send(message) => {
                        if self.writes {
                            inputs = vec![Input::Written];
                        }
                        match message.into_frame() {
                            Frame::Text(text) => {
                                Did::Send(serde_json::from_str(&text).expect("JSON"))
                            }
                            Frame::Binary(data) => Did::SendAudio(data.to_vec()),
                        }
                    }
                    Output::Close { code, reason } => Did::Close(code, reason),
                    Output::Resolve { ticket, result } => Did::Resolve(ticket, result),
                    Output::Emit(event) => Did::Emit(event),
                    Output::End(reason) => Did::End(reason),
                });
            }
        }
    }

    pub(super) fn text(&mut self, message: Value) {
        self.input(Input::Text(message.to_string()));
    }

    pub(super) fn accept(&mut self, id: u32) {
        self.text(json!({"id": id, "type": "result", "success": true, "result": null}));
    }

    pub(super) fn refuse(&mut self, id: u32) {
        let error = json!({"code": "unknown_command", "message": "Unknown command."});
        self.text(json!({"id": id, "type": "result", "success": false, "error": error}));
    }

    pub(super) fn event(&mut self, id: u32, event: Value) {
        self.text(json!({"id": id, "type": "event", "event": event}));
    }

    pub(super) fn command(&mut self, command: Command) -> Ticket {
        self.last_ticket += 1;
        self.input(Input::Command(self.last_ticket, command));
        self.last_ticket
    }

    /// Lets the time pass, with a tick at each deadline.
    pub(super) fn wait(&mut self, time: Duration) {
        let end = self.now + time;
        while let Some(deadline) = self.machine.deadline().filter(|at| *at <= end) {
            self.now = deadline;
            self.input(Input::Tick);
        }
        self.now = end;
    }

    /// Everything done since the last call, in order.
    pub(super) fn did(&mut self) -> Vec<Did> {
        std::mem::take(&mut self.did)
    }

    /// The messages sent since the last call. Forgets everything else that was done.
    pub(super) fn sent(&mut self) -> Vec<Value> {
        let sent = self.did().into_iter().filter_map(|did| match did {
            Did::Send(message) => Some(message),
            _ => None,
        });
        sent.collect()
    }

    /// The events reported since the last call. Forgets everything else that was done.
    pub(super) fn events(&mut self) -> Vec<Event> {
        let events = self.did().into_iter().filter_map(|did| match did {
            Did::Emit(event) => Some(event),
            _ => None,
        });
        events.collect()
    }
}

fn request() -> Command {
    Command::Request {
        kind: "config/get".to_owned(),
        fields: Fields::new(),
        limit: LIMIT,
    }
}

fn subscribe(key: Key) -> Command {
    Command::Subscribe {
        key,
        kind: "assist_pipeline/run".to_owned(),
        fields: Fields::new(),
        limit: LIMIT,
    }
}

fn call(service: &str) -> Command {
    Command::CallService {
        domain: "light".to_owned(),
        service: service.to_owned(),
        entity_id: "light.kitchen".to_owned(),
        data: None,
    }
}

/// The message of [`call`].
fn called(id: u32, service: &str) -> Did {
    Did::Send(json!({
        "id": id,
        "type": "call_service",
        "domain": "light",
        "service": service,
        "target": {"entity_id": "light.kitchen"},
    }))
}

fn accepted(ticket: Ticket) -> Did {
    Did::Resolve(ticket, Ok(Value::Null))
}

fn refused(ticket: Ticket, error: RequestError) -> Did {
    Did::Resolve(ticket, Err(error))
}

// From the opening to the end

#[test]
fn a_connection_without_the_component_becomes_ready() {
    let mut run = Run::new(&config());
    run.input(Input::Opened);
    assert_eq!(run.did(), []);

    run.text(json!({"type": "auth_required", "ha_version": "2026.12.3"}));
    let auth = json!({"type": "auth", "access_token": "secret-token"});
    assert_eq!(run.did(), [Did::Send(auth)]);

    run.text(json!({"type": "auth_ok", "ha_version": "2026.12.3"}));
    let ha_version = "2026.12.3".to_owned();
    let expected = [
        Did::Emit(Event::Authenticated { ha_version }),
        Did::Send(json!({"id": 1, "type": "unfoldedcircle/info"})),
    ];
    assert_eq!(run.did(), expected);

    run.refuse(1);
    let used = json!({"id": 2, "type": "subscribe_entities", "entity_ids": ["light.kitchen"]});
    let loaded = json!({"id": 3, "type": "subscribe_events", "event_type": "component_loaded"});
    assert_eq!(run.did(), [Did::Send(used), Did::Send(loaded)]);

    run.accept(2);
    let ready = Event::Ready { component: false };
    assert_eq!(run.did(), [Did::Emit(ready)]);
    run.accept(3);
    assert_eq!(run.did(), []);
}

#[test]
fn a_failed_attempt_ends_as_unreachable() {
    let mut run = Run::new(&config());
    let error = ConnectError::Io {
        kind: io::ErrorKind::ConnectionRefused,
        message: "connection refused".to_owned(),
    };
    run.input(Input::AttemptFailed(error.clone()));
    assert_eq!(run.did(), [Did::End(EndReason::Unreachable(error))]);
}

#[test]
fn each_cause_ends_a_usable_connection_with_its_close_frame_and_reason() {
    let close = |code, reason| vec![Did::Close(code, ""), Did::End(reason)];
    let end = |reason| vec![Did::End(reason)];
    let lost = Loss::ByServer {
        code: Some(1001),
        reason: "going away".to_owned(),
    };
    let invalid = json!({"type": "auth_invalid", "message": "Invalid"}).to_string();
    let causes = [
        (Input::Text(invalid), close(1000, EndReason::Unauthorized)),
        (
            Input::Text("no json".to_owned()),
            close(1007, EndReason::Protocol(ProtocolError::NotJson)),
        ),
        (
            Input::Binary,
            close(1003, EndReason::Protocol(ProtocolError::Binary)),
        ),
        (Input::CloseRequested, close(1000, EndReason::Closed)),
        (
            Input::Ended(Gone::Lost(lost.clone())),
            end(EndReason::Lost(lost)),
        ),
        (
            Input::Ended(Gone::KeepAlive),
            end(EndReason::HeartbeatTimeout),
        ),
    ];
    for (cause, expected) in causes {
        let mut run = Run::ready(&config());
        run.input(cause);
        assert_eq!(run.did(), expected);
        assert_eq!(run.machine.deadline(), None);
        // Texts that were on their way, and the transport that confirms the end.
        run.text(json!({"type": "auth_required"}));
        run.input(Input::Ended(Gone::ClosedLocally));
        run.input(Input::Tick);
        assert_eq!(run.did(), []);
    }
}

#[test]
fn a_transport_error_after_the_opening_waits_for_the_reason_of_the_end() {
    let mut run = Run::ready(&config());
    run.input(Input::AttemptFailed(ConnectError::Other(
        "reset".to_owned(),
    )));
    assert_eq!(run.did(), []);
    let loss = Loss::Failed("reset".to_owned());
    run.input(Input::Ended(Gone::Lost(loss.clone())));
    assert_eq!(run.did(), [Did::End(EndReason::Lost(loss))]);
}

#[test]
fn a_second_auth_message_changes_nothing() {
    let mut run = Run::ready(&config());
    run.text(json!({"type": "auth_required"}));
    run.text(json!({"type": "auth_ok", "ha_version": "1"}));
    assert_eq!(run.did(), []);
}

// The heartbeat

#[test]
fn no_ping_is_sent_before_the_authentication() {
    let mut run = Run::new(&config());
    run.input(Input::Opened);
    run.text(json!({"type": "auth_required"}));
    run.did();
    run.wait(secs(21));
    assert_eq!(run.did(), []);

    run.text(json!({"type": "auth_ok"}));
    run.refuse(1);
    run.did();
    run.wait(secs(19));
    let ping = |did: &Did| matches!(did, Did::Send(message) if message["type"] == "ping");
    assert_eq!(run.did().iter().filter(|did| ping(did)).count(), 1);
}

#[test]
fn a_silent_server_ends_as_a_heartbeat_timeout() {
    for mut run in [Run::new(&config()), Run::ready(&config())] {
        run.input(Input::Opened);
        run.wait(secs(100));
        let did = run.did();
        let [.., close, end] = &did[..] else {
            panic!("{did:?}");
        };
        assert_eq!(close, &Did::Close(1000, "heartbeat timeout"));
        assert_eq!(end, &Did::End(EndReason::HeartbeatTimeout));
    }
}

#[test]
fn a_busy_connection_does_not_hide_a_missing_answer() {
    let mut run = Run::ready(&config());
    // Never a tick: there is always something to read before the time comes.
    for _ in 0..100 {
        run.now += secs(1);
        run.text(json!({"type": "news"}));
    }
    assert_eq!(
        run.did().last(),
        Some(&Did::End(EndReason::HeartbeatTimeout))
    );
}

#[test]
fn an_answer_that_arrives_with_the_deadline_counts() {
    let mut run = Run::ready(&config());
    run.now += secs(41);
    run.text(json!({"id": 4, "type": "pong"}));
    assert!(!run.did().iter().any(|did| matches!(did, Did::End(_))));
}

#[test]
fn a_ping_without_a_place_in_the_queue_counts_as_sent() {
    let mut run = Run::ready(&config());
    run.writes = false;
    fill(&mut run);
    run.did();
    run.wait(secs(100));
    assert_eq!(
        run.did().last(),
        Some(&Did::End(EndReason::HeartbeatTimeout))
    );
}

/// Fills the queue with messages that are never dropped, while the transport writes nothing.
fn fill(run: &mut Run) {
    while run.machine.outbox.has_room() {
        run.command(Command::Audio(Message::audio(1, &Vec::new())));
    }
}

// Messages to send

#[test]
fn a_rejected_token_sends_nothing_more() {
    let mut run = Run::ready(&config());
    run.writes = false;
    for service in ["turn_on", "turn_off", "toggle"] {
        run.command(call(service));
    }
    run.did();
    run.text(json!({"type": "auth_invalid", "message": "Invalid access token"}));
    run.input(Input::Written);
    let expected = [Did::Close(1000, ""), Did::End(EndReason::Unauthorized)];
    assert_eq!(run.did(), expected);
}

#[test]
fn what_waits_is_sent_before_the_owner_closes() {
    let mut run = Run::ready(&config());
    run.writes = false;
    for service in ["turn_on", "turn_off", "toggle"] {
        run.command(call(service));
    }
    run.did();
    run.input(Input::CloseRequested);
    let expected = [
        called(5, "turn_off"),
        called(6, "toggle"),
        Did::Close(1000, ""),
        Did::End(EndReason::Closed),
    ];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_message_follows_when_the_one_before_is_written() {
    let mut run = Run::ready(&config());
    run.writes = false;
    let first = run.command(call("turn_on"));
    let second = run.command(call("turn_off"));
    let expected = [accepted(first), called(4, "turn_on"), accepted(second)];
    assert_eq!(run.did(), expected);
    run.input(Input::Written);
    assert_eq!(run.did(), [called(5, "turn_off")]);
}

#[test]
fn a_service_call_is_not_sent_late() {
    let mut run = Run::ready(&config());
    run.writes = false;
    run.command(call("turn_on"));
    run.command(call("turn_off"));
    run.did();
    run.now += secs(8);
    run.writes = true;
    run.input(Input::Written);
    run.command(call("toggle"));
    let services = run
        .sent()
        .into_iter()
        .filter_map(|sent| sent.get("service").cloned());
    assert_eq!(services.collect::<Vec<_>>(), ["toggle"]);
}

#[test]
fn a_full_queue_refuses_the_owner_and_no_message_of_the_client() {
    let mut run = Run::authenticated(&config());
    run.writes = false;
    fill(&mut run);
    run.did();
    let commands = [
        request(),
        subscribe(KEY),
        call("turn_on"),
        Command::GetStates {
            key: KEY,
            entity_ids: Vec::new(),
        },
        Command::Audio(Message::audio(1, &[2])),
    ];
    for command in commands {
        let ticket = run.command(command);
        assert_eq!(run.did(), [refused(ticket, RequestError::Busy)]);
    }

    run.refuse(1);
    run.writes = true;
    run.input(Input::Written);
    let sent = run.sent();
    // The refused ones have used no identifier.
    let expected = [
        json!({"id": 2, "type": "subscribe_entities", "entity_ids": ["light.kitchen"]}),
        json!({"id": 3, "type": "subscribe_events", "event_type": "component_loaded"}),
    ];
    assert_eq!(sent, expected);
}

#[test]
fn a_changed_set_of_entities_is_taken_also_when_the_queue_is_full() {
    let mut run = Run::ready(&config());
    run.writes = false;
    fill(&mut run);
    run.did();
    let used = vec!["light.den".to_owned()].into();
    run.command(Command::SetSubscribedEntities(used));
    let did = run.did();
    assert!(matches!(did[..], [Did::Resolve(_, Ok(_))]), "{did:?}");
    run.writes = true;
    run.input(Input::Written);
    assert_eq!(run.sent()[1]["entity_ids"], json!(["light.den"]));
}

#[test]
fn audio_is_the_handler_and_the_data() {
    let mut run = Run::ready(&config());
    for data in [vec![7, 8], Vec::new()] {
        run.command(Command::Audio(Message::audio(1, &data)));
    }
    let expected = [
        accepted(1),
        Did::SendAudio(vec![1, 7, 8]),
        accepted(2),
        Did::SendAudio(vec![1]),
    ];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_service_call_has_its_data_only_if_there_is_some() {
    let mut run = Run::ready(&config());
    run.command(Command::CallService {
        domain: "light".to_owned(),
        service: "turn_on".to_owned(),
        entity_id: "light.kitchen".to_owned(),
        data: Some(Fields::from_iter([("brightness".to_owned(), 120.into())])),
    });
    run.command(call("turn_off"));
    let sent = run.sent();
    assert_eq!(sent[0]["service_data"], json!({"brightness": 120}));
    assert_eq!(sent[1].get("service_data"), None);
}

// Requests and subscriptions

#[test]
fn nothing_is_requested_before_the_authentication_or_after_the_end() {
    let mut run = Run::new(&config());
    run.input(Input::Opened);
    let commands = || {
        [
            request(),
            subscribe(KEY),
            call("turn_on"),
            Command::Unsubscribe {
                key: KEY,
                limit: LIMIT,
            },
        ]
    };
    for command in commands() {
        let ticket = run.command(command);
        assert_eq!(run.did(), [refused(ticket, RequestError::NotReady)]);
    }
    run.input(Input::CloseRequested);
    run.did();
    for command in commands() {
        let ticket = run.command(command);
        let ended = RequestError::ConnectionEnded;
        assert_eq!(run.did(), [refused(ticket, ended)]);
    }
}

#[test]
fn a_request_is_resolved_with_its_result() {
    let mut run = Run::ready(&config());
    let ticket = run.command(request());
    let sent = json!({"id": 4, "type": "config/get"});
    assert_eq!(run.did(), [Did::Send(sent)]);
    run.text(json!({"id": 4, "type": "result", "success": true, "result": [1]}));
    assert_eq!(run.did(), [Did::Resolve(ticket, Ok(json!([1])))]);
}

#[test]
fn an_answer_that_does_not_come_ends_the_request_and_not_the_connection() {
    let mut run = Run::ready(&config());
    let ticket = run.command(request());
    run.command(subscribe(KEY));
    run.did();
    run.wait(LIMIT);
    let what = Update::Refused(RequestError::Timeout);
    let expected = [
        refused(ticket, RequestError::Timeout),
        Did::Emit(Event::Subscription { key: KEY, what }),
    ];
    assert_eq!(run.did(), expected);
    run.accept(4);
    assert_eq!(run.did(), []);
}

#[test]
fn a_time_limit_counts_also_when_no_tick_comes() {
    let mut run = Run::ready(&config());
    let ticket = run.command(request());
    run.did();
    run.now += LIMIT;
    run.text(json!({"type": "pong"}));
    assert_eq!(run.did(), [refused(ticket, RequestError::Timeout)]);
}

#[test]
fn waiting_requests_are_resolved_before_the_end() {
    let mut run = Run::ready(&config());
    let ticket = run.command(request());
    run.did();
    run.input(Input::CloseRequested);
    let expected = [
        Did::Close(1000, ""),
        refused(ticket, RequestError::ConnectionEnded),
        Did::End(EndReason::Closed),
    ];
    assert_eq!(run.did(), expected);
}

#[test]
fn a_subscription_reports_with_its_key_until_it_is_ended() {
    let mut run = Run::ready(&config());
    run.command(subscribe(KEY));
    run.did();
    run.accept(4);
    run.event(4, json!({"type": "run-start"}));
    let event = |what| Event::Subscription { key: KEY, what };
    let expected = [
        event(Update::Started),
        event(Update::Event(json!({"type": "run-start"}))),
    ];
    assert_eq!(run.events(), expected);

    let limit = LIMIT;
    let ticket = run.command(Command::Unsubscribe { key: KEY, limit });
    let sent = json!({"id": 5, "type": "unsubscribe_events", "subscription": 4});
    assert_eq!(run.did(), [Did::Send(sent)]);
    run.event(4, json!({"type": "run-end"}));
    run.accept(5);
    assert_eq!(run.did(), [accepted(ticket)]);
    // There is nothing left to end.
    let ticket = run.command(Command::Unsubscribe { key: KEY, limit });
    assert_eq!(run.did(), [accepted(ticket)]);
}

#[test]
fn a_forgotten_subscription_is_silent() {
    let mut run = Run::ready(&config());
    run.command(subscribe(KEY));
    run.accept(4);
    run.did();
    let ticket = run.command(Command::Forget(KEY));
    run.event(4, json!({"type": "run-start"}));
    assert_eq!(run.did(), [accepted(ticket)]);
}

#[test]
fn a_waiting_service_call_has_a_deadline_of_its_own() {
    let mut run = Run::ready(&config());
    run.writes = false;
    run.command(request());
    // Later than the first repeat of the request for the component.
    run.wait(secs(6));
    run.command(call("turn_on"));
    assert_eq!(run.machine.outbox.deadline(), Some(run.now + secs(5)));
    assert_eq!(run.machine.deadline(), Some(run.now + secs(5)));
}
