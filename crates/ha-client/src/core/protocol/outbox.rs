// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What waits to be sent.
//!
//! The transport gets one message at a time and the next one when that is written. So what Home
//! Assistant does not take waits here, where a command that has become too old can be dropped.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tracing::warn;

use super::{Message, SendError};

/// How many messages may wait. The one that is being written is not counted.
pub const MAX_WAITING: usize = 256;

/// How long a service call may wait. After that it is dropped: a command that arrives late does
/// something the user no longer expects.
pub const MAX_CALL_WAIT: Duration = Duration::from_secs(5);

/// The queue of the messages to send, in their order.
#[derive(Debug, Default)]
pub struct Outbox {
    waiting: VecDeque<Waiting>,
    /// The transport has a message that is not written yet.
    writing: bool,
}

#[derive(Debug)]
struct Waiting {
    message: Message,
    /// When the message is dropped. Only a service call is.
    drop_at: Option<Instant>,
}

impl Waiting {
    fn is_too_old(&self, now: Instant) -> bool {
        self.drop_at.is_some_and(|drop_at| drop_at <= now)
    }
}

impl Outbox {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether one more message can wait, once [`expire`](Self::expire) was called. Ask before a
    /// message is made with [`Session`](super::Session): one that is refused here has already used
    /// its identifier, and its answer would be waited for.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.waiting.len() < MAX_WAITING
    }

    /// Adds a message at the end. [`next`](Self::next) gives it out when its turn comes.
    ///
    /// # Errors
    ///
    /// [`SendError::Busy`] if too many are waiting. The message is not sent then.
    pub fn push(&mut self, message: Message, now: Instant) -> Result<(), SendError> {
        self.expire(now);
        if !self.has_room() {
            return Err(SendError::Busy);
        }
        self.push_own(message, now);
        Ok(())
    }

    /// Adds a message the client sends for itself, such as a subscription, also when too many are
    /// waiting: without it the connection would not work. The client has only a few of them.
    pub fn push_own(&mut self, message: Message, now: Instant) {
        let drop_at = match message.service_call() {
            Some(_) => now.checked_add(MAX_CALL_WAIT),
            None => None,
        };
        self.waiting.push_back(Waiting { message, drop_at });
    }

    /// The next message for the transport, or `None` while it still writes the one before. To be
    /// called after each [`push`](Self::push) and [`written`](Self::written).
    pub fn next(&mut self, now: Instant) -> Option<Message> {
        self.expire(now);
        if self.writing {
            return None;
        }
        let next = self.waiting.pop_front()?;
        self.writing = true;
        Some(next.message)
    }

    /// The transport has written the message it got from [`next`](Self::next).
    pub fn written(&mut self) {
        self.writing = false;
    }

    /// Drops the service calls that have waited too long.
    pub fn expire(&mut self, now: Instant) {
        self.waiting.retain(|waiting| {
            let too_old = waiting.is_too_old(now);
            if too_old && let Some(call) = waiting.message.service_call() {
                let limit = MAX_CALL_WAIT.as_secs();
                warn!(
                    "Service call {call} is dropped: it could not be sent within {limit} seconds"
                );
            }
            !too_old
        });
    }

    /// When [`expire`](Self::expire) has something to drop.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.waiting.iter().filter_map(|w| w.drop_at).min()
    }

    /// Takes everything that waits, to be handed to the transport at once before a close frame. A
    /// service call that has waited too long is dropped here as well.
    pub fn take_rest(&mut self, now: Instant) -> Vec<Message> {
        self.expire(now);
        self.waiting.drain(..).map(|w| w.message).collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::core::protocol::Fields;

    const SECOND: Duration = Duration::from_secs(1);

    fn message(id: u32, kind: &str) -> Message {
        Message::numbered(id, kind, Fields::new())
    }

    fn call(id: u32) -> Message {
        let fields = json!({
            "domain": "media_player",
            "service": "volume_set",
            "target": {"entity_id": "media_player.den"},
            "service_data": {"volume_level": 0.75},
        });
        match fields {
            Value::Object(fields) => Message::numbered(id, "call_service", fields),
            _ => unreachable!("an object"),
        }
    }

    /// An outbox whose transport is writing a message and does not get it done.
    fn blocked(now: Instant) -> Outbox {
        let mut outbox = Outbox::new();
        outbox.push(message(1, "ping"), now).expect("room");
        assert!(outbox.next(now).is_some());
        outbox
    }

    /// Takes what is left, one message after the other.
    fn drain(outbox: &mut Outbox, now: Instant) -> Vec<Message> {
        std::iter::from_fn(|| {
            outbox.written();
            outbox.next(now)
        })
        .collect()
    }

    #[test]
    fn messages_are_given_out_one_at_a_time_and_in_order() {
        let now = Instant::now();
        let mut outbox = Outbox::new();
        let audio = Message::audio(1, &[2]);
        for message in [message(1, "ping"), audio.clone(), message(2, "ping")] {
            outbox.push(message, now).expect("room");
        }

        assert_eq!(outbox.next(now), Some(message(1, "ping")));
        assert_eq!(outbox.next(now), None);
        outbox.written();
        assert_eq!(outbox.next(now), Some(audio));
        outbox.written();
        assert_eq!(outbox.next(now), Some(message(2, "ping")));
        outbox.written();
        assert_eq!(outbox.next(now), None);
    }

    #[test]
    fn a_service_call_is_dropped_after_five_seconds_and_not_before() {
        let start = Instant::now();
        let mut outbox = blocked(start);
        outbox.push(call(2), start).expect("room");
        assert_eq!(outbox.deadline(), Some(start + 5 * SECOND));

        outbox.expire(start + 5 * SECOND - Duration::from_millis(1));
        assert_eq!(outbox.waiting.len(), 1);
        outbox.expire(start + 5 * SECOND);
        assert_eq!(outbox.waiting.len(), 0);
        assert_eq!(outbox.deadline(), None);
    }

    #[test]
    fn an_old_service_call_is_not_sent_when_the_write_ends_before_the_tick() {
        let start = Instant::now();
        let mut outbox = blocked(start);
        outbox.push(call(2), start).expect("room");
        outbox.push(call(3), start + 4 * SECOND).expect("room");

        let sent = drain(&mut outbox, start + 8 * SECOND);
        assert_eq!(sent, [call(3)]);
    }

    #[test]
    fn everything_but_a_service_call_waits_as_long_as_it_takes() {
        let start = Instant::now();
        let mut outbox = blocked(start);
        let kept = [
            message(2, "get_states"),
            message(3, "subscribe_events"),
            Message::audio(1, &[2]),
        ];
        for message in &kept {
            outbox.push(message.clone(), start).expect("room");
        }
        assert_eq!(outbox.deadline(), None);

        let sent = drain(&mut outbox, start + 3600 * SECOND);
        assert_eq!(sent, kept);
    }

    #[test]
    fn the_257th_waiting_message_is_refused() {
        let now = Instant::now();
        let mut outbox = blocked(now);
        for id in 0..256 {
            outbox.push(message(id, "ping"), now).expect("room");
        }
        assert!(!outbox.has_room());
        let refused = outbox.push(message(256, "ping"), now);
        assert_eq!(refused, Err(SendError::Busy));

        outbox.written();
        assert!(outbox.next(now).is_some());
        assert!(outbox.has_room());
    }

    #[test]
    fn a_message_of_the_client_itself_waits_behind_a_full_queue() {
        let now = Instant::now();
        let mut outbox = blocked(now);
        for id in 0..256 {
            outbox.push(message(id, "ping"), now).expect("room");
        }
        let own = message(256, "subscribe_events");
        outbox.push_own(own.clone(), now);
        assert_eq!(outbox.take_rest(now).last(), Some(&own));
    }

    #[test]
    fn a_dropped_service_call_makes_room() {
        let start = Instant::now();
        let mut outbox = blocked(start);
        for id in 0..256 {
            outbox.push(call(id), start).expect("room");
        }
        let later = start + 5 * SECOND;
        assert_eq!(outbox.push(call(256), later), Ok(()));
        assert_eq!(outbox.take_rest(later), [call(256)]);
    }

    #[test]
    fn at_a_close_the_rest_is_taken_without_the_old_service_calls() {
        let start = Instant::now();
        let mut outbox = blocked(start);
        outbox.push(call(2), start).expect("room");
        outbox.push(message(3, "ping"), start).expect("room");
        outbox.push(call(4), start + SECOND).expect("room");

        let rest = outbox.take_rest(start + 5 * SECOND);
        assert_eq!(rest, [message(3, "ping"), call(4)]);
        assert_eq!(drain(&mut outbox, start + 5 * SECOND), []);
    }

    #[test]
    fn the_log_names_a_service_call_without_its_data() {
        let call = call(2);
        let named = call.service_call().map(ToString::to_string);
        let expected = "media_player.volume_set for media_player.den";
        assert_eq!(named.as_deref(), Some(expected));
    }
}
