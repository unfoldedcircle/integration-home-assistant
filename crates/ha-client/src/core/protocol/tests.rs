// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

use serde_json::json;

use super::outbox::MAX_CALL_WAIT;
use super::*;

const LIMIT: Duration = Duration::from_secs(5);
const KEY: Key = Key::new(1);

fn content(message: Message) -> Value {
    match message.into_frame() {
        Frame::Text(text) => serde_json::from_str(&text).expect("JSON"),
        Frame::Binary(_) => panic!("a binary message"),
    }
}

fn request(session: &mut Session, now: Instant) -> u32 {
    let request = session.request("config/get", Fields::new(), now, LIMIT);
    request.expect("sent").id
}

fn subscribe(session: &mut Session, key: Key, now: Instant) -> u32 {
    let subscription = session.subscribe(key, "assist_pipeline/run", Fields::new(), now, LIMIT);
    subscription.expect("sent").id
}

fn result(session: &mut Session, id: u32, now: Instant) -> Received {
    let text = json!({"id": id, "type": "result", "success": true, "result": id});
    session.on_text(&text.to_string(), now)
}

fn refusal(session: &mut Session, id: u32, now: Instant) -> Received {
    let error = json!({"code": "not_found", "message": "Gone"});
    let text = json!({"id": id, "type": "result", "success": false, "error": error});
    session.on_text(&text.to_string(), now)
}

fn event(session: &mut Session, id: u32, now: Instant) -> Received {
    let text = json!({"id": id, "type": "event", "event": {"type": "run-start"}});
    session.on_text(&text.to_string(), now)
}

fn failed() -> RequestError {
    RequestError::Failed {
        code: "not_found".to_owned(),
        message: "Gone".to_owned(),
    }
}

fn started(key: Key) -> Received {
    Received::Subscription {
        key,
        what: Update::Started,
    }
}

fn event_of(key: Key) -> Received {
    Received::Subscription {
        key,
        what: Update::Event(json!({"type": "run-start"})),
    }
}

// Messages that need no identifier

#[test]
fn what_ends_a_connection_is_told_apart_from_what_does_not() {
    let now = Instant::now();
    let mut session = Session::new();
    let mut read = |text: &str| session.on_text(text, now);

    let rejected = Received::AuthInvalid {
        message: "Invalid access token".to_owned(),
    };
    let text = r#"{"type": "auth_invalid", "message": "Invalid access token"}"#;
    assert_eq!(read(text), rejected);
    assert_eq!(read("no json"), Received::Unreadable);
    assert_eq!(read("[1, 2]"), Received::Unreadable);

    for text in [
        r#"{"type": "news"}"#,
        r#"{"id": 1}"#,
        r#"{"id": 9, "type": "result", "success": true}"#,
        r#"{"id": 9, "type": "result", "success": false}"#,
        r#"{"id": 9, "type": "event", "event": {}}"#,
    ] {
        assert_eq!(read(text), Received::Ignored, "{text}");
    }
}

#[test]
fn a_pong_counts_with_any_identifier_or_none() {
    let now = Instant::now();
    let mut session = Session::new();
    for text in [r#"{"id": 77, "type": "pong"}"#, r#"{"type": "pong"}"#] {
        assert_eq!(session.on_text(text, now), Received::Pong);
    }
}

// Identifiers and requests

#[test]
fn identifiers_count_from_1_and_auth_has_none() {
    let mut session = Session::new();
    assert_eq!(content(Session::auth("token")).get("id"), None);
    let first = session.ping().expect("sent");
    assert_eq!(content(first.message), json!({"id": 1, "type": "ping"}));
    let second = session.send("get_states", Fields::new()).expect("sent");
    let expected = json!({"id": 2, "type": "get_states"});
    assert_eq!(content(second.message), expected);
}

#[test]
fn a_result_resolves_its_request_and_no_other() {
    let now = Instant::now();
    let mut session = Session::new();
    let first = request(&mut session, now);
    let second = request(&mut session, now);

    let resolved = |id: u32| Received::Result {
        id,
        outcome: Ok(id.into()),
    };
    assert_eq!(result(&mut session, second, now), resolved(second));
    assert_eq!(result(&mut session, second, now), Received::Ignored);
    assert_eq!(result(&mut session, first, now), resolved(first));
}

#[test]
fn a_failed_result_resolves_with_the_error_of_home_assistant() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = request(&mut session, now);
    let outcome = Err(failed());
    assert_eq!(
        refusal(&mut session, id, now),
        Received::Result { id, outcome }
    );
}

#[test]
fn the_result_of_a_message_nobody_waits_for_is_ignored() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = session
        .send("call_service", Fields::new())
        .expect("sent")
        .id;
    assert_eq!(refusal(&mut session, id, now), Received::Ignored);
}

#[test]
fn a_request_ends_at_its_time_limit_and_a_late_result_is_ignored() {
    let start = Instant::now();
    let mut session = Session::new();
    let first = request(&mut session, start);
    let second = request(&mut session, start + LIMIT / 2);
    assert_eq!(session.deadline(), Some(start + LIMIT));

    let before = start + LIMIT - Duration::from_millis(1);
    assert_eq!(session.expire(before), []);
    let over = session.expire(start + LIMIT);
    assert_eq!(over, [Unanswered::Request(first)]);
    let late = result(&mut session, first, start + LIMIT);
    assert_eq!(late, Received::Ignored);
    assert_eq!(session.deadline(), Some(start + LIMIT / 2 + LIMIT));
    assert_ne!(
        result(&mut session, second, start + LIMIT),
        Received::Ignored
    );
    assert_eq!(session.deadline(), None);
}

#[test]
fn a_result_after_the_limit_is_late_before_expire_was_called() {
    let start = Instant::now();
    let mut session = Session::new();
    let id = request(&mut session, start);
    let late = result(&mut session, id, start + LIMIT);
    assert_eq!(late, Received::Ignored);
    let over = session.expire(start + LIMIT);
    assert_eq!(over, [Unanswered::Request(id)]);
}

#[test]
fn a_time_limit_beyond_the_clock_does_not_panic() {
    let now = Instant::now();
    let mut session = Session::new();
    let endless = session.request("config/get", Fields::new(), now, Duration::MAX);
    assert!(endless.is_ok());
    assert_eq!(session.deadline(), None);
}

#[test]
fn the_65th_waiting_request_is_refused() {
    let now = Instant::now();
    let mut session = Session::new();
    for _ in 0..64 {
        request(&mut session, now);
    }
    let refused = session.request("config/get", Fields::new(), now, LIMIT);
    assert_eq!(refused, Err(SendError::Busy));

    // The client itself is not kept from asking, and a result makes room. No identifier is lost.
    let own = session.own_request("unfoldedcircle/info", Fields::new());
    assert_eq!(own.expect("sent").id, 65);
    result(&mut session, 1, now);
    assert_eq!(request(&mut session, now), 66);
}

#[test]
fn the_end_returns_everything_that_is_open() {
    let now = Instant::now();
    let mut session = Session::new();
    let answered = request(&mut session, now);
    result(&mut session, answered, now);
    let waiting = request(&mut session, now);
    let subscription = subscribe(&mut session, KEY, now);
    result(&mut session, subscription, now);
    let own = session.own_request("get_states", Fields::new());
    let own = own.expect("sent").id;

    let open = [
        Unanswered::Request(waiting),
        Unanswered::Subscription(KEY),
        Unanswered::Own(own),
    ];
    assert_eq!(session.end(), open);
    assert_eq!(session.end(), []);
    assert_eq!(session.deadline(), None);
    assert_eq!(event(&mut session, subscription, now), Received::Ignored);
}

#[test]
fn after_the_last_identifier_nothing_can_be_sent() {
    let now = Instant::now();
    let mut session = Session {
        last_id: u32::MAX - 1,
        ..Session::default()
    };
    assert_eq!(session.ping().expect("sent").id, u32::MAX);
    assert_eq!(session.ping(), Err(SendError::IdentifiersUsedUp));
    let request = session.request("config/get", Fields::new(), now, LIMIT);
    assert_eq!(request, Err(SendError::IdentifiersUsedUp));
    assert_eq!(session.end(), []);
}

// Requests and subscriptions of the client itself

#[test]
fn a_request_of_the_client_itself_has_no_time_limit() {
    let start = Instant::now();
    let mut session = Session::new();
    let own = session.own_request("unfoldedcircle/info", Fields::new());
    let id = own.expect("sent").id;
    let later = start + Duration::from_secs(3600);
    assert_eq!(session.deadline(), None);
    assert_eq!(session.expire(later), []);
    let outcome = Ok(id.into());
    assert_eq!(
        result(&mut session, id, later),
        Received::Result { id, outcome }
    );
}

#[test]
fn events_of_an_own_subscription_come_with_its_identifier_until_it_is_forgotten() {
    let now = Instant::now();
    let mut session = Session::new();
    let own = session.own_subscribe("subscribe_events", Fields::new());
    let id = own.expect("sent").id;
    let outcome = Ok(id.into());
    assert_eq!(
        result(&mut session, id, now),
        Received::Result { id, outcome }
    );
    let expected = Received::Event {
        id,
        event: json!({"type": "run-start"}),
    };
    assert_eq!(event(&mut session, id, now), expected);
    session.own_forget(id);
    assert_eq!(event(&mut session, id, now), Received::Ignored);
}

#[test]
fn a_refused_own_subscription_has_no_events() {
    let now = Instant::now();
    let mut session = Session::new();
    let own = session.own_subscribe("subscribe_events", Fields::new());
    let id = own.expect("sent").id;
    let outcome = Err(failed());
    assert_eq!(
        refusal(&mut session, id, now),
        Received::Result { id, outcome }
    );
    assert_eq!(event(&mut session, id, now), Received::Ignored);
}

#[test]
fn a_forgotten_own_request_is_not_resolved() {
    let now = Instant::now();
    let mut session = Session::new();
    let own = session.own_request("get_states", Fields::new());
    let id = own.expect("sent").id;
    session.own_forget(id);
    assert_eq!(result(&mut session, id, now), Received::Ignored);
}

// Subscriptions of the owner

#[test]
fn a_subscription_is_reported_with_its_key() {
    let now = Instant::now();
    let mut session = Session::new();
    let other = Key::new(2);
    let first = subscribe(&mut session, KEY, now);
    let second = subscribe(&mut session, other, now);

    assert_eq!(result(&mut session, second, now), started(other));
    assert_eq!(event(&mut session, second, now), event_of(other));
    assert_eq!(result(&mut session, first, now), started(KEY));
    assert_eq!(event(&mut session, first, now), event_of(KEY));
    assert_eq!(event(&mut session, first, now), event_of(KEY));
}

#[test]
fn an_event_before_the_result_is_not_lost() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = subscribe(&mut session, KEY, now);
    assert_eq!(event(&mut session, id, now), event_of(KEY));
    assert_eq!(result(&mut session, id, now), started(KEY));
}

#[test]
fn a_refused_subscription_is_over() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = subscribe(&mut session, KEY, now);
    let refused = Received::Subscription {
        key: KEY,
        what: Update::Refused(failed()),
    };
    assert_eq!(refusal(&mut session, id, now), refused);
    assert_eq!(event(&mut session, id, now), Received::Ignored);
    assert_eq!(session.unsubscribe(KEY, now, LIMIT), Ok(None));
}

#[test]
fn a_confirmed_subscription_has_no_time_limit_and_an_unconfirmed_one_has() {
    let start = Instant::now();
    let mut session = Session::new();
    let other = Key::new(2);
    let confirmed = subscribe(&mut session, KEY, start);
    let unconfirmed = subscribe(&mut session, other, start);
    result(&mut session, confirmed, start);

    let later = start + LIMIT;
    assert_eq!(session.expire(later), [Unanswered::Subscription(other)]);
    assert_eq!(event(&mut session, confirmed, later), event_of(KEY));
    let late = result(&mut session, unconfirmed, later);
    assert_eq!(late, Received::Ignored);
    assert_eq!(event(&mut session, unconfirmed, later), Received::Ignored);
}

#[test]
fn unsubscribe_names_the_subscription_and_ends_its_events() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = subscribe(&mut session, KEY, now);
    result(&mut session, id, now);

    let sent = session.unsubscribe(KEY, now, LIMIT);
    let sent = sent.expect("sent").expect("a known subscription");
    let request = sent.id;
    let expected = json!({"id": request, "type": "unsubscribe_events", "subscription": id});
    assert_eq!(content(sent.message), expected);
    assert_eq!(event(&mut session, id, now), Received::Ignored);
    let outcome = Ok(request.into());
    assert_eq!(
        result(&mut session, request, now),
        Received::Result {
            id: request,
            outcome
        }
    );
}

#[test]
fn a_forgotten_subscription_has_no_events_and_sends_nothing() {
    let now = Instant::now();
    let mut session = Session::new();
    let id = subscribe(&mut session, KEY, now);
    result(&mut session, id, now);
    session.forget(KEY);
    assert_eq!(event(&mut session, id, now), Received::Ignored);
    assert_eq!(session.ping().expect("sent").id, id + 1);
}

#[test]
fn the_17th_subscription_is_refused() {
    let now = Instant::now();
    let mut session = Session::new();
    for number in 0..16 {
        let id = subscribe(&mut session, Key::new(number), now);
        result(&mut session, id, now);
    }
    let next = Key::new(16);
    let refused = session.subscribe(next, "assist_pipeline/run", Fields::new(), now, LIMIT);
    assert_eq!(refused, Err(SendError::Busy));

    session.forget(Key::new(3));
    subscribe(&mut session, next, now);
}

#[test]
fn a_key_in_use_is_refused() {
    let now = Instant::now();
    let mut session = Session::new();
    subscribe(&mut session, KEY, now);
    let again = session.subscribe(KEY, "assist_pipeline/run", Fields::new(), now, LIMIT);
    assert_eq!(again, Err(SendError::Busy));
}

// Together with the outbox

#[test]
fn identifiers_still_rise_after_a_dropped_service_call() {
    let start = Instant::now();
    let mut session = Session::new();
    let mut outbox = Outbox::new();
    let mut push = |outbox: &mut Outbox, kind: &str, now| {
        let sent = session.send(kind, Fields::new()).expect("sent");
        outbox.push(sent.message, now).expect("room");
    };
    push(&mut outbox, "get_states", start);
    assert!(outbox.next(start).is_some());
    push(&mut outbox, "call_service", start);
    push(&mut outbox, "get_states", start);
    push(&mut outbox, "call_service", start + LIMIT);

    let later = start + MAX_CALL_WAIT;
    let sent: Vec<Value> = std::iter::from_fn(|| {
        outbox.written();
        outbox.next(later)
    })
    .map(|message| content(message)["id"].clone())
    .collect();
    assert_eq!(sent, [3, 4]);
}

/// Numbers that look random and are the same in each run.
struct Numbers(u64);

impl Numbers {
    /// The next number below `end`.
    fn below(&mut self, end: u64) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }
}

#[test]
fn any_order_of_calls_gives_identifiers_that_rise_by_one() {
    for seed in 1..=200 {
        let mut numbers = Numbers(seed);
        let mut session = Session::new();
        let mut now = Instant::now();
        let mut last_id = 0;
        for step in 0..500 {
            let key = Key::new(numbers.below(20));
            let known = u32::try_from(numbers.below(u64::from(last_id) + 2)).expect("small");
            let none = Fields::new();
            let sent = match numbers.below(13) {
                0 => session.ping().map(Some),
                1 => session.send("call_service", none).map(Some),
                2 | 3 => session.request("config/get", none, now, LIMIT).map(Some),
                4 | 5 => session
                    .subscribe(key, "assist_pipeline/run", none, now, LIMIT)
                    .map(Some),
                6 => session.unsubscribe(key, now, LIMIT),
                7 => session.own_request("get_states", none).map(Some),
                8 => session.own_subscribe("subscribe_events", none).map(Some),
                other => {
                    match other {
                        9 => session.forget(key),
                        10 => session.own_forget(known),
                        11 => drop(result(&mut session, known, now)),
                        _ => {
                            now += Duration::from_millis(numbers.below(1000));
                            session.expire(now);
                        }
                    }
                    Ok(None)
                }
            };
            let Ok(Some(sent)) = sent else {
                continue;
            };
            last_id += 1;
            assert_eq!(sent.id, last_id, "seed {seed}, step {step}");
            assert_eq!(content(sent.message)["id"], last_id);
        }
        assert!(last_id > 100, "seed {seed}: only {last_id} messages");
    }
}
