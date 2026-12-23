// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! One authenticated dialogue: messages, identifiers, requests and subscriptions.
//!
//! [`Session`] makes the messages and recognises the answers, [`Outbox`] keeps the messages until
//! the transport takes them. The two do not know each other: their owner asks the outbox whether it
//! [has room](Outbox::has_room), lets the session make the message, and puts it into the outbox.
//!
//! Neither knows whether the authentication is done or the connection is over. That is the owner's.

mod message;
mod outbox;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::RequestError;
use message::Incoming;

pub use message::{Fields, Frame, Message};
pub use outbox::Outbox;

/// How many requests of the owner may wait for their result, subscriptions that are not confirmed
/// included.
pub const MAX_REQUESTS: usize = 64;

/// How many subscriptions the owner may have at a time.
pub const MAX_SUBSCRIPTIONS: usize = 16;

/// The name of a subscription. The owner has it before it subscribes, so no event can arrive before
/// the owner knows whose it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(u64);

impl Key {
    /// The key with this number. Each subscription of a connection needs another one.
    #[must_use]
    pub(crate) const fn new(number: u64) -> Self {
        Self(number)
    }
}

/// Why a message was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendError {
    /// Too much is waiting already.
    Busy,
    /// Every identifier was used: the connection has to end.
    IdentifiersUsedUp,
}

/// A message to send, with its identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// The identifier, by which the answer is recognised.
    pub id: u32,
    /// The message.
    pub message: Message,
}

/// What a text of Home Assistant was.
#[derive(Debug, Clone, PartialEq)]
pub enum Received {
    /// It waits for [`Session::auth`].
    AuthRequired,
    /// The access token was accepted.
    AuthOk {
        /// The version of Home Assistant. Empty if it sent none.
        ha_version: String,
    },
    /// The access token was rejected.
    AuthInvalid {
        /// The reason. Empty if it sent none.
        message: String,
    },
    /// The answer to a ping.
    Pong,
    /// The result of a request, or of a subscription of the client itself.
    Result {
        /// The identifier of the request.
        id: u32,
        /// The content of the result, or [`RequestError::Failed`].
        outcome: Result<Value, RequestError>,
    },
    /// An event of a subscription of the client itself.
    Event {
        /// The identifier of the subscription.
        id: u32,
        /// The event as it was sent.
        event: Value,
    },
    /// Something about a subscription of the owner.
    Subscription {
        /// Which one.
        key: Key,
        /// What happened.
        what: Update,
    },
    /// Nothing the client waits for or knows.
    Ignored,
    /// No JSON object.
    Unreadable,
}

/// What happened with a subscription.
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    /// Home Assistant confirmed it.
    Started,
    /// It was refused. Nothing follows.
    Refused(RequestError),
    /// An event as it was sent.
    Event(Value),
}

/// A request or a subscription that is over without an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// A request of the owner, by its identifier.
    Request(u32),
    /// A subscription of the owner.
    Subscription(Key),
    /// A request or a subscription of the client itself, by its identifier.
    Own(u32),
}

/// The messages, identifiers, requests and subscriptions of one connection.
///
/// Requests and subscriptions come in two kinds. Those of the owner of the client have a time limit
/// and are limited in number. Those the client makes for itself (`own_…`) have neither: it keeps
/// one of each purpose and [forgets](Self::own_forget) one that it replaces.
#[derive(Debug, Default)]
pub struct Session {
    /// The identifier used last. The first one is 1.
    last_id: u32,
    /// What is known by its identifier.
    open: BTreeMap<u32, Open>,
}

#[derive(Debug)]
struct Open {
    what: What,
    /// Whether the result is still to come. Afterwards only a subscription is kept.
    waiting: bool,
    /// When the wait for the result is over.
    until: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Request,
    Subscription(Key),
    OwnRequest,
    OwnSubscription,
}

impl Open {
    fn is_over(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| until <= now)
    }

    fn is_own(&self) -> bool {
        matches!(self.what, What::OwnRequest | What::OwnSubscription)
    }
}

impl Session {
    /// A new dialogue, whose first identifier is 1.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sorts a text of Home Assistant.
    ///
    /// An answer that arrives when the time of its request is over is ignored, also if
    /// [`expire`](Self::expire) was not called yet.
    pub fn on_text(&mut self, text: &str, now: Instant) -> Received {
        match Incoming::read(text) {
            Incoming::AuthRequired => Received::AuthRequired,
            Incoming::AuthOk { ha_version } => Received::AuthOk { ha_version },
            Incoming::AuthInvalid { message } => Received::AuthInvalid { message },
            Incoming::Pong => Received::Pong,
            Incoming::Result { id, outcome } => self.on_result(id, outcome, now),
            Incoming::Event { id, event } => self.on_event(id, event, now),
            Incoming::Unknown => Received::Ignored,
            Incoming::Unreadable => Received::Unreadable,
        }
    }

    fn on_result(
        &mut self,
        id: u32,
        outcome: Result<Value, RequestError>,
        now: Instant,
    ) -> Received {
        let Some(open) = self.open.get_mut(&id) else {
            return Received::Ignored;
        };
        if !open.waiting || open.is_over(now) {
            return Received::Ignored;
        }
        open.waiting = false;
        open.until = None;
        let what = open.what;
        let stays = matches!(what, What::Subscription(_) | What::OwnSubscription);
        if !stays || outcome.is_err() {
            self.open.remove(&id);
        }
        match what {
            What::Subscription(key) => Received::Subscription {
                key,
                what: match outcome {
                    Ok(_) => Update::Started,
                    Err(error) => Update::Refused(error),
                },
            },
            What::Request | What::OwnRequest | What::OwnSubscription => {
                Received::Result { id, outcome }
            }
        }
    }

    fn on_event(&self, id: u32, event: Value, now: Instant) -> Received {
        let open = self.open.get(&id).filter(|open| !open.is_over(now));
        match open.map(|open| open.what) {
            Some(What::Subscription(key)) => Received::Subscription {
                key,
                what: Update::Event(event),
            },
            Some(What::OwnSubscription) => Received::Event { id, event },
            Some(What::Request | What::OwnRequest) | None => Received::Ignored,
        }
    }

    /// The answer to [`Received::AuthRequired`].
    #[must_use]
    pub fn auth(token: &str) -> Message {
        Message::auth(token)
    }

    /// A message of the type `ping`. Its answer is [`Received::Pong`].
    ///
    /// # Errors
    ///
    /// [`SendError::IdentifiersUsedUp`]
    pub fn ping(&mut self) -> Result<Outgoing, SendError> {
        self.send("ping", Fields::new())
    }

    /// A message whose answer nobody waits for, such as `call_service`. Its result is ignored.
    ///
    /// # Errors
    ///
    /// [`SendError::IdentifiersUsedUp`]
    pub fn send(&mut self, kind: &str, fields: Fields) -> Result<Outgoing, SendError> {
        let id = self.last_id.checked_add(1);
        let id = id.ok_or(SendError::IdentifiersUsedUp)?;
        self.last_id = id;
        Ok(Outgoing {
            id,
            message: Message::numbered(id, kind, fields),
        })
    }

    /// A request of the owner. Its answer is a [`Received::Result`], or it is returned by
    /// [`expire`](Self::expire) when no answer came within the limit.
    ///
    /// # Errors
    ///
    /// [`SendError::Busy`] if [`MAX_REQUESTS`] are waiting, or [`SendError::IdentifiersUsedUp`]
    pub fn request(
        &mut self,
        kind: &str,
        fields: Fields,
        now: Instant,
        limit: Duration,
    ) -> Result<Outgoing, SendError> {
        self.open_limited(What::Request, kind, fields, now, limit)
    }

    /// A subscription of the owner. What happens with it is a [`Received::Subscription`] with this
    /// key. When Home Assistant does not confirm it within the limit, it is over and returned by
    /// [`expire`](Self::expire).
    ///
    /// # Errors
    ///
    /// [`SendError::Busy`] if [`MAX_SUBSCRIPTIONS`] exist, [`MAX_REQUESTS`] are waiting, or the key
    /// is in use, or [`SendError::IdentifiersUsedUp`]
    pub fn subscribe(
        &mut self,
        key: Key,
        kind: &str,
        fields: Fields,
        now: Instant,
        limit: Duration,
    ) -> Result<Outgoing, SendError> {
        let subscriptions = self.open.values();
        let subscriptions = subscriptions.filter(|open| matches!(open.what, What::Subscription(_)));
        if subscriptions.count() >= MAX_SUBSCRIPTIONS || self.id_of(key).is_some() {
            return Err(SendError::Busy);
        }
        self.open_limited(What::Subscription(key), kind, fields, now, limit)
    }

    /// Ends a subscription of the owner with `unsubscribe_events`, which is a request of its own.
    /// Nothing more is reported of the subscription, also what Home Assistant has already sent.
    /// `None` if there is no such subscription (any more): then nothing is to be sent.
    ///
    /// # Errors
    ///
    /// As for [`request`](Self::request). The subscription stays then.
    pub fn unsubscribe(
        &mut self,
        key: Key,
        now: Instant,
        limit: Duration,
    ) -> Result<Option<Outgoing>, SendError> {
        let Some(subscription) = self.id_of(key) else {
            return Ok(None);
        };
        let fields = Fields::from_iter([("subscription".to_owned(), subscription.into())]);
        let outgoing = self.request("unsubscribe_events", fields, now, limit)?;
        self.open.remove(&subscription);
        Ok(Some(outgoing))
    }

    /// Ends a subscription of the owner on this side only. Its further events are ignored.
    pub fn forget(&mut self, key: Key) {
        if let Some(id) = self.id_of(key) {
            self.open.remove(&id);
        }
    }

    /// A request of the client itself, without a time limit. Its answer is a [`Received::Result`].
    ///
    /// # Errors
    ///
    /// [`SendError::IdentifiersUsedUp`]
    pub fn own_request(&mut self, kind: &str, fields: Fields) -> Result<Outgoing, SendError> {
        self.open(What::OwnRequest, kind, fields, None)
    }

    /// A subscription of the client itself, without a time limit. Its answer is a
    /// [`Received::Result`], and its events are [`Received::Event`] with the same identifier.
    ///
    /// # Errors
    ///
    /// [`SendError::IdentifiersUsedUp`]
    pub fn own_subscribe(&mut self, kind: &str, fields: Fields) -> Result<Outgoing, SendError> {
        self.open(What::OwnSubscription, kind, fields, None)
    }

    /// Ignores the answer and the events of a request or a subscription of the client itself from
    /// now on.
    pub fn own_forget(&mut self, id: u32) {
        if self.open.get(&id).is_some_and(Open::is_own) {
            self.open.remove(&id);
        }
    }

    /// Ends the requests and the subscriptions whose time is over, and returns them. An answer that
    /// still comes is ignored.
    pub fn expire(&mut self, now: Instant) -> Vec<Unanswered> {
        let over = self.open.extract_if(.., |_, open| open.is_over(now));
        over.map(|(id, open)| unanswered(id, &open)).collect()
    }

    /// When [`expire`](Self::expire) has something to return.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.open.values().filter_map(|open| open.until).min()
    }

    /// Ends everything because the connection is over. Returns the requests that have no answer and
    /// every subscription.
    pub fn end(&mut self) -> Vec<Unanswered> {
        let open = std::mem::take(&mut self.open);
        open.iter()
            .map(|(id, open)| unanswered(*id, open))
            .collect()
    }

    /// Opens a request or a subscription of the owner, if not too many of them are waiting.
    fn open_limited(
        &mut self,
        what: What,
        kind: &str,
        fields: Fields,
        now: Instant,
        limit: Duration,
    ) -> Result<Outgoing, SendError> {
        let waiting = self.open.values();
        let waiting = waiting.filter(|open| open.waiting && !open.is_own());
        if waiting.count() >= MAX_REQUESTS {
            return Err(SendError::Busy);
        }
        // A limit beyond the end of the clock is none.
        self.open(what, kind, fields, now.checked_add(limit))
    }

    fn open(
        &mut self,
        what: What,
        kind: &str,
        fields: Fields,
        until: Option<Instant>,
    ) -> Result<Outgoing, SendError> {
        let outgoing = self.send(kind, fields)?;
        let open = Open {
            what,
            waiting: true,
            until,
        };
        self.open.insert(outgoing.id, open);
        Ok(outgoing)
    }

    fn id_of(&self, key: Key) -> Option<u32> {
        let mut open = self.open.iter();
        let found = open.find(|(_, open)| open.what == What::Subscription(key));
        found.map(|(id, _)| *id)
    }
}

fn unanswered(id: u32, open: &Open) -> Unanswered {
    match open.what {
        What::Request => Unanswered::Request(id),
        What::Subscription(key) => Unanswered::Subscription(key),
        What::OwnRequest | What::OwnSubscription => Unanswered::Own(id),
    }
}

#[cfg(test)]
mod tests;
