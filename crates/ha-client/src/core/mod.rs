// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The protocol without input and output: it takes what happened and the current time, and returns
//! what to do. No socket, task, timer, clock or random number is used here.
//!
//! [`Machine`] joins the parts: [`link`] knows the life of a connection, [`protocol`] the messages
//! and what waits for an answer or to be sent, [`component`] the source of the state changes, which
//! is [`used`] without the component. [`short`] reads the states of `subscribe_entities`.

mod component;
mod link;
mod protocol;
mod short;
mod used;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use time::OffsetDateTime;
use tracing::{error, info};

use crate::{AccessToken, Config, ConnectError, EndReason, ProtocolError, RequestError};
use component::{Component, Done, Meaning};
use link::{Link, Phase};
use protocol::{Outbox, Received, SendError, Session, Unanswered};

pub use component::EntityState;
pub use link::{Gone, Heartbeat};
pub use protocol::{Fields, Frame, Key, MAX_SUBSCRIPTIONS, Message, Update};
pub use short::{ShortChange, ShortEvent, ShortStates};
pub use used::{Revision, UsedEntities};

/// What happened on a connection, in the order it happened.
///
/// The `Debug` output shows what the user has at home: do not log it.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Home Assistant accepted the access token. Requests are possible from now on.
    Authenticated {
        /// The version of Home Assistant. Empty if it sent none.
        ha_version: String,
    },
    /// The connection is usable: the states of the used entities are reported from now on. Sent
    /// once.
    Ready {
        /// Whether they come from the Unfolded Circle component of Home Assistant. If not,
        /// [`Event::FirstStates`] follows.
        component: bool,
    },
    /// The component was found on a connection that was usable without it. State changes come from
    /// the component from now on, and no [`Event::FirstStates`] follows any more. Changes in between
    /// can be missed: read the states again.
    ComponentFound,
    /// Without the component: the current states of the entities the Remotes use. A change after it
    /// is newer.
    ///
    /// It follows [`Event::Ready`], and comes again with all states after each other set of
    /// [`set_subscribed_entities`](crate::HaClient::set_subscribed_entities) and each
    /// [`resubscribe`](crate::HaClient::resubscribe), for the last one of them. If no entity is
    /// used, nothing is asked of Home Assistant, and it is empty.
    FirstStates {
        /// Which set of used entities it is for: it answers what has this revision or a lower one.
        revision: Revision,
        /// The states, sorted by the identifiers.
        states: Vec<EntityState>,
        /// The used entities Home Assistant does not have. An identifier that is not in the form of
        /// Home Assistant is not one of them.
        missing: Vec<String>,
        /// Whether these are the states of all entities of Home Assistant, because a Remote is
        /// subscribed to all.
        whole: bool,
    },
    /// The answer to [`get_states`](crate::HaClient::get_states).
    ///
    /// Its place among the changes is the one Home Assistant gave it: a change before it is
    /// contained, a change after it is newer.
    States {
        /// The key of the request.
        key: Key,
        /// The states.
        states: Vec<EntityState>,
    },
    /// A newer [`get_states`](crate::HaClient::get_states) has replaced this one, which gets no
    /// answer.
    StatesReplaced {
        /// The key of the replaced request.
        key: Key,
    },
    /// The state or the attributes of an entity have changed.
    StateChanged {
        /// The new state. Its text can be empty.
        entity: EntityState,
        /// When it happened, by the clock of Home Assistant.
        time_fired: Option<OffsetDateTime>,
    },
    /// An entity was removed from Home Assistant, or has another identifier now.
    Removed {
        /// The identifier it had.
        entity_id: String,
    },
    /// A user has chosen the entities of the Remote in Home Assistant: these, with their states.
    ComponentEntities(Vec<EntityState>),
    /// Something happened with a [subscription](crate::HaClient::subscribe).
    Subscription {
        /// Its key.
        key: Key,
        /// What happened.
        what: Update,
    },
    /// The connection is over. The last event.
    Ended(EndReason),
}

/// Names a [`Command`] until its [`Output::Resolve`].
pub type Ticket = u64;

/// What the owner of the client wants.
pub enum Command {
    /// Is resolved with the content of the result.
    Request {
        kind: String,
        fields: Fields,
        limit: Duration,
    },
    /// This one and the following ones are resolved when their message has its place in the queue,
    /// if they are not refused.
    Subscribe {
        key: Key,
        kind: String,
        fields: Fields,
        limit: Duration,
    },
    /// Is resolved with the result, or at once if there is no such subscription.
    Unsubscribe {
        key: Key,
        limit: Duration,
    },
    Forget(Key),
    GetStates {
        key: Key,
        entity_ids: Vec<String>,
    },
    CallService {
        domain: String,
        service: String,
        entity_id: String,
        data: Option<Fields>,
    },
    /// The message is [`Message::audio`].
    Audio(Message),
    SetRemoteName(String),
    /// This one and the next one are resolved with their [`Revision`].
    SetSubscribedEntities(UsedEntities),
    Resubscribe,
}

/// What happened.
pub enum Input {
    /// The transport established the connection.
    Opened,
    /// The transport reports an error. It has a meaning only while the attempt runs: an
    /// established connection ends with [`Input::Ended`].
    AttemptFailed(ConnectError),
    /// A text message arrived.
    Text(String),
    /// A binary message arrived.
    Binary,
    /// The transport reports the end of the connection.
    Ended(Gone),
    /// The transport has written the message of the last [`Output::Send`].
    Written,
    /// The owner wants something. The ticket is new.
    Command(Ticket, Command),
    /// The owner closes the client.
    CloseRequested,
    /// The time of [`Machine::deadline`] has come.
    Tick,
}

/// What to do, in this order.
#[derive(Debug, PartialEq)]
pub enum Output {
    /// Hand this message to the transport, and say when it is [written](Input::Written). There is
    /// more than one only before a close, when nobody waits for them to be written any more.
    Send(Message),
    /// Close the connection with this close frame, after the messages handed over before.
    Close { code: u16, reason: &'static str },
    /// Tell the owner what became of a command. Each one is resolved once.
    Resolve {
        ticket: Ticket,
        result: Result<Value, RequestError>,
    },
    /// Report this event. It is never [`Event::Ended`].
    Emit(Event),
    /// The connection is over: stop the transport and report the reason. Nothing follows, ever.
    End(EndReason),
}

/// One connection to Home Assistant, from the attempt to its end.
#[derive(Debug)]
pub struct Machine {
    token: AccessToken,
    login_only: bool,
    link: Link,
    session: Session,
    outbox: Outbox,
    component: Component,
    /// The access token is sent once on a connection.
    auth_sent: bool,
    /// The requests of the owner that wait, by the identifier of their message.
    tickets: BTreeMap<u32, Ticket>,
}

impl Machine {
    /// A connection whose attempt is about to start.
    pub fn new(config: &Config) -> Self {
        Self {
            token: config.token.clone(),
            login_only: config.login_only,
            link: Link::new(config.heartbeat),
            session: Session::new(),
            outbox: Outbox::new(),
            component: Component::new(config),
            auth_sent: false,
            tickets: BTreeMap::new(),
        }
    }

    /// When [`Input::Tick`] is wanted, if nothing else happens before.
    pub fn deadline(&self) -> Option<Instant> {
        if self.has_ended() {
            return None;
        }
        let deadlines = [
            self.session.deadline(),
            self.outbox.deadline(),
            self.link.deadline(),
            self.component.deadline(),
        ];
        deadlines.into_iter().flatten().min()
    }

    /// Takes what happened at the time `now`, and returns what to do.
    ///
    /// What the time has brought is done with every input, not only with a tick: a busy connection
    /// may never get to one.
    pub fn handle(&mut self, input: Input, now: Instant) -> Vec<Output> {
        let mut out = Vec::new();
        if self.has_ended() {
            if let Input::Command(ticket, _) = input {
                let result = Err(RequestError::ConnectionEnded);
                out.push(Output::Resolve { ticket, result });
            }
            return out;
        }
        self.expire(now, &mut out);
        self.take(input, now, &mut out);
        // After the input: it can be the answer the heartbeat waits for.
        self.tick(now, &mut out);
        if !self.has_ended()
            && let Some(message) = self.outbox.next(now)
        {
            out.push(Output::Send(message));
        }
        out
    }

    fn has_ended(&self) -> bool {
        self.link.phase() == Phase::Ended
    }

    fn expire(&mut self, now: Instant, out: &mut Vec<Output>) {
        self.outbox.expire(now);
        for unanswered in self.session.expire(now) {
            match unanswered {
                Unanswered::Request(id) => self.resolve(id, Err(RequestError::Timeout), out),
                Unanswered::Subscription(key) => out.push(Output::Emit(Event::Subscription {
                    key,
                    what: Update::Refused(RequestError::Timeout),
                })),
                // They have no time limit.
                Unanswered::Own(_) => {}
            }
        }
    }

    fn tick(&mut self, now: Instant, out: &mut Vec<Output>) {
        self.link(link::Input::Tick, now, out);
        if !self.has_ended() {
            let done = self.component.repeat(&mut self.session, now);
            self.settle(done, now, out);
        }
    }

    fn take(&mut self, input: Input, now: Instant, out: &mut Vec<Output>) {
        let input = match input {
            Input::Text(text) => return self.on_text(&text, now, out),
            Input::Command(ticket, command) => return self.on_command(ticket, command, now, out),
            Input::Written => return self.outbox.written(),
            Input::Opened => link::Input::Opened,
            Input::AttemptFailed(error) => link::Input::AttemptFailed(error),
            Input::Binary => link::Input::Fault(ProtocolError::Binary),
            Input::Ended(gone) => link::Input::Ended(gone),
            Input::CloseRequested => link::Input::CloseRequested,
            // Done with every input.
            Input::Tick => return,
        };
        self.link(input, now, out);
    }

    fn on_text(&mut self, text: &str, now: Instant, out: &mut Vec<Output>) {
        match self.session.on_text(text, now) {
            Received::AuthRequired => {
                if !self.auth_sent {
                    self.auth_sent = true;
                    let auth = Session::auth(self.token.expose());
                    self.outbox.push_own(auth, now);
                }
            }
            Received::AuthOk { ha_version } => {
                let reached = self.link(link::Input::Authenticated, now, out);
                if reached == Some(Phase::Authenticated) {
                    info!("Authenticated with Home Assistant {ha_version}");
                    // Before the owner hears of it and sends its own requests.
                    if !self.login_only {
                        let messages = self.component.start(&ha_version, &mut self.session, now);
                        self.send_own(messages, now, out);
                    }
                    out.push(Output::Emit(Event::Authenticated { ha_version }));
                }
            }
            Received::AuthInvalid { message } => {
                error!("Home Assistant rejected the access token: {message}");
                self.link(link::Input::Rejected, now, out);
            }
            Received::Pong => {
                self.link(link::Input::Pong, now, out);
            }
            Received::Result { id, outcome } => {
                if self.tickets.contains_key(&id) {
                    return self.resolve(id, outcome, out);
                }
                let component = &mut self.component;
                let done = component.on_result(id, outcome, &mut self.session, now);
                self.settle(done, now, out);
            }
            Received::Event { id, event } => {
                let done = self.component.on_event(id, event, &mut self.session);
                self.settle(done, now, out);
            }
            Received::Subscription { key, what } => {
                out.push(Output::Emit(Event::Subscription { key, what }));
            }
            Received::Ignored => {}
            Received::Unreadable => self.fault(ProtocolError::NotJson, now, out),
        }
    }

    /// Sends what the component wants to send, and reports what it has understood.
    fn settle(&mut self, done: Result<Done, SendError>, now: Instant, out: &mut Vec<Output>) {
        let (messages, meanings) = match done {
            Ok(Done { messages, meanings }) => (Ok(messages), meanings),
            Err(error) => (Err(error), Vec::new()),
        };
        self.send_own(messages, now, out);
        for meaning in meanings {
            self.on_meaning(meaning, now, out);
        }
    }

    fn on_meaning(&mut self, meaning: Meaning, now: Instant, out: &mut Vec<Output>) {
        let event = match meaning {
            Meaning::Source { component } => {
                let reached = self.link(link::Input::Usable, now, out);
                match (reached, component) {
                    (Some(_), component) => Event::Ready { component },
                    (None, true) => Event::ComponentFound,
                    (None, false) => return,
                }
            }
            Meaning::First {
                revision,
                states,
                missing,
                whole,
            } => Event::FirstStates {
                revision,
                states,
                missing,
                whole,
            },
            Meaning::States { key, states } => Event::States { key, states },
            Meaning::Changed { entity, time_fired } => Event::StateChanged { entity, time_fired },
            Meaning::Removed(entity_id) => Event::Removed { entity_id },
            Meaning::Entities(entities) => Event::ComponentEntities(entities),
            Meaning::Fault(fault) => return self.fault(fault, now, out),
        };
        out.push(Output::Emit(event));
    }

    fn on_command(
        &mut self,
        ticket: Ticket,
        command: Command,
        now: Instant,
        out: &mut Vec<Output>,
    ) {
        let refused = match self.execute(command, now, out) {
            Ok(Reply::Now(content)) => {
                let result = Ok(content);
                return out.push(Output::Resolve { ticket, result });
            }
            Ok(Reply::ResultOf(id)) => {
                self.tickets.insert(id, ticket);
                return;
            }
            Err(refused) => refused,
        };
        let (error, fault) = match refused {
            Refused::NotReady => (RequestError::NotReady, None),
            Refused::NotSent(SendError::Busy) => (RequestError::Busy, None),
            Refused::NotSent(SendError::IdentifiersUsedUp) => (
                RequestError::ConnectionEnded,
                Some(ProtocolError::IdentifiersUsedUp),
            ),
        };
        let result = Err(error);
        out.push(Output::Resolve { ticket, result });
        if let Some(fault) = fault {
            self.fault(fault, now, out);
        }
    }

    /// Executes a command. Returns what it is resolved with.
    fn execute(
        &mut self,
        command: Command,
        now: Instant,
        out: &mut Vec<Output>,
    ) -> Result<Reply, Refused> {
        let sends = match command {
            // What they change is used by a later message as well.
            Command::SetRemoteName(_) | Command::SetSubscribedEntities(_) => {
                self.component.is_found()
            }
            Command::Forget(_) | Command::Resubscribe => false,
            _ => true,
        };
        if sends {
            if !matches!(self.link.phase(), Phase::Authenticated | Phase::Usable) {
                return Err(Refused::NotReady);
            }
            // Asked before the message is made: a refused one would have used its identifier.
            if !self.outbox.has_room() {
                return Err(Refused::NotSent(SendError::Busy));
            }
        }
        let session = &mut self.session;
        let component = &mut self.component;
        let messages = match command {
            Command::Request {
                kind,
                fields,
                limit,
            } => {
                let request = session.request(&kind, fields, now, limit)?;
                self.outbox.push(request.message, now)?;
                return Ok(Reply::ResultOf(request.id));
            }
            Command::Unsubscribe { key, limit } => {
                let Some(request) = session.unsubscribe(key, now, limit)? else {
                    return Ok(Reply::Now(Value::Null));
                };
                self.outbox.push(request.message, now)?;
                return Ok(Reply::ResultOf(request.id));
            }
            Command::Subscribe {
                key,
                kind,
                fields,
                limit,
            } => {
                let subscription = session.subscribe(key, &kind, fields, now, limit)?;
                vec![subscription.message]
            }
            Command::Forget(key) => {
                session.forget(key);
                Vec::new()
            }
            Command::CallService {
                domain,
                service,
                entity_id,
                data,
            } => {
                let mut fields = Fields::from_iter([
                    ("domain".to_owned(), domain.into()),
                    ("service".to_owned(), service.into()),
                    ("target".to_owned(), json!({"entity_id": entity_id})),
                ]);
                if let Some(data) = data {
                    fields.insert("service_data".to_owned(), data.into());
                }
                vec![session.send("call_service", fields)?.message]
            }
            Command::Audio(message) => vec![message],
            Command::GetStates { key, entity_ids } => {
                let (messages, replaced) = component.get_states(key, &entity_ids, session)?;
                if let Some(key) = replaced {
                    out.push(Output::Emit(Event::StatesReplaced { key }));
                }
                messages
            }
            Command::SetRemoteName(name) => component.set_remote_name(name, session)?,
            Command::SetSubscribedEntities(entities) => {
                let done = component.set_entities(entities, session, now)?;
                self.settle(Ok(done), now, out);
                return Ok(Reply::Now(self.component.revision().into_value()));
            }
            Command::Resubscribe => {
                let done = component.resubscribe(session, now)?;
                self.settle(Ok(done), now, out);
                return Ok(Reply::Now(self.component.revision().into_value()));
            }
        };
        for message in messages {
            // One command can need more than the one place that was free.
            self.outbox.push_own(message, now);
        }
        Ok(Reply::Now(Value::Null))
    }

    /// Queues messages of the client itself.
    fn send_own(
        &mut self,
        messages: Result<Vec<Message>, SendError>,
        now: Instant,
        out: &mut Vec<Output>,
    ) {
        match messages {
            Ok(messages) => {
                for message in messages {
                    self.outbox.push_own(message, now);
                }
            }
            Err(_) => self.fault(ProtocolError::IdentifiersUsedUp, now, out),
        }
    }

    fn resolve(&mut self, id: u32, result: Result<Value, RequestError>, out: &mut Vec<Output>) {
        if let Some(ticket) = self.tickets.remove(&id) {
            out.push(Output::Resolve { ticket, result });
        }
    }

    fn fault(&mut self, fault: ProtocolError, now: Instant, out: &mut Vec<Output>) {
        self.link(link::Input::Fault(fault), now, out);
    }

    /// Tells the link what happened, and does what it wants. Returns the phase it has reached.
    fn link(&mut self, input: link::Input, now: Instant, out: &mut Vec<Output>) -> Option<Phase> {
        let by_owner = input == link::Input::CloseRequested;
        let mut reached = None;
        for output in self.link.handle(input, now) {
            match output {
                link::Output::SendPing => self.ping(now, out),
                link::Output::Close { code, reason } => {
                    // What waits is only worth sending if the connection was in order.
                    if by_owner {
                        let rest = self.outbox.take_rest(now);
                        out.extend(rest.into_iter().map(Output::Send));
                    }
                    out.push(Output::Close { code, reason });
                }
                link::Output::Report(phase) => reached = Some(phase),
                link::Output::End(reason) => {
                    for unanswered in self.session.end() {
                        if let Unanswered::Request(id) = unanswered {
                            self.resolve(id, Err(RequestError::ConnectionEnded), out);
                        }
                    }
                    out.push(Output::End(reason));
                }
            }
        }
        reached
    }

    fn ping(&mut self, now: Instant, out: &mut Vec<Output>) {
        // One that finds no room counts as sent: its missing answer ends the connection.
        if self.outbox.has_room() {
            let ping = self.session.ping().map(|ping| vec![ping.message]);
            self.send_own(ping, now, out);
        }
    }
}

/// What a command is resolved with.
enum Reply {
    /// This, at once.
    Now(Value),
    /// The result of the message with this identifier.
    ResultOf(u32),
}

/// Why a command was not executed.
enum Refused {
    /// The connection is not authenticated yet.
    NotReady,
    NotSent(SendError),
}

impl From<SendError> for Refused {
    fn from(error: SendError) -> Self {
        Self::NotSent(error)
    }
}

#[cfg(test)]
mod tests;
