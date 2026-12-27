// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The Tokio layer: one task owns a connection, and executes what the core decides.

use std::collections::{HashMap, VecDeque};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::{debug, error, info, warn};
use ucr_ws_client::{DisconnectReason, WsClient, WsEvent, WsEvents};

use crate::core::{
    Command, Event, Fields, Frame, Gone, Input, Key, MAX_SUBSCRIPTIONS, Machine, Message, Output,
    Revision, Ticket, UsedEntities,
};
use crate::{Config, ConfigError, ConnectError, EndReason, Loss, RequestError};

/// How many requests of the handles may wait for the task.
const MAX_REQUESTS_WAITING: usize = 64;

/// How many events may wait for the owner.
const MAX_EVENTS_WAITING: usize = 64;

/// The name of the client in the log of the transport.
const TRANSPORT_NAME: &str = "home-assistant";

/// Starts one attempt to connect to Home Assistant, and returns at once.
///
/// What becomes of it is told by the [`Events`]: [`Event::Ready`] once the connection is usable,
/// or [`Event::Ended`] with the reason. The client does not connect again: for that, start a new
/// one if the reason [allows it](EndReason::may_retry).
///
/// For an address with `wss`, the application has to install a crypto provider of `rustls` for the
/// process before.
///
/// # Errors
///
/// [`ConfigError`] if a setting cannot be used. No attempt is made then.
///
/// # Panics
///
/// Outside of a Tokio runtime.
pub fn connect(config: Config) -> Result<(HaClient, Events), ConfigError> {
    let transport = WsClient::builder(TRANSPORT_NAME, config.url.as_str(), config.transport()?);
    let transport = transport.map_err(|error| ConfigError(error.to_string()))?;
    info!("Connecting to Home Assistant at {}", config.address());
    let (transport, incoming) = transport.spawn_events();

    let (inbox_sender, inbox) = mpsc::channel(MAX_REQUESTS_WAITING);
    let (events_sender, events) = mpsc::channel(MAX_EVENTS_WAITING);
    let (end_sender, end) = oneshot::channel();
    let (gone_sender, gone) = watch::channel(());
    let close = Arc::new(Notify::new());
    let task = Task {
        machine: Machine::new(&config),
        trace_incoming: config.trace_incoming,
        trace_outgoing: config.trace_outgoing,
        transport,
        incoming,
        writing: None,
        write_failed: None,
        inbox,
        close: close.clone(),
        last_ticket: 0,
        replies: HashMap::new(),
        events: events_sender,
        backlog: VecDeque::new(),
        end: Some(end_sender),
        _gone: gone_sender,
    };
    tokio::spawn(task.run());

    let shared = Shared {
        inbox: inbox_sender,
        close,
        gone,
        last_key: AtomicU64::new(0),
    };
    let events = Events {
        waiting: events,
        end: Some(end),
    };
    Ok((HaClient(Arc::new(shared)), events))
}

/// The handle of a connection to Home Assistant, cheap to clone. When the last one is dropped, the
/// connection is closed as with [`close`](Self::close).
///
/// A request needs an authenticated connection: before [`Event::Authenticated`] it is answered with
/// [`RequestError::NotReady`], and after the end of the connection with
/// [`RequestError::ConnectionEnded`]. Nothing of it is sent then, now or later.
///
/// Dropping the future of a request does not take the request back, unless it still waited for a
/// place in the queue of the client.
#[derive(Debug, Clone)]
pub struct HaClient(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    inbox: mpsc::Sender<Request>,
    /// Tells the task to close the connection.
    close: Arc<Notify>,
    /// Its sender is dropped with the task.
    gone: watch::Receiver<()>,
    last_key: AtomicU64,
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.close.notify_one();
    }
}

/// A command of a handle, and where its answer goes.
struct Request {
    command: Command,
    reply: Reply,
}

type Reply = oneshot::Sender<Result<Value, RequestError>>;

impl HaClient {
    /// A new key for [`get_states`](Self::get_states) or [`subscribe`](Self::subscribe). It is
    /// taken before the request, so no event can arrive before its key is known.
    #[must_use]
    pub fn new_key(&self) -> Key {
        Key::new(self.0.last_key.fetch_add(1, Ordering::Relaxed))
    }

    /// Asks for the states of entities. They come as [`Event::States`] with this key.
    ///
    /// With the Unfolded Circle component, these are the listed entities and those a user chose in
    /// Home Assistant, or all for an empty list. Without it, the list is ignored and these are all
    /// entities.
    ///
    /// A newer request replaces one that is not answered yet: the older one has the event
    /// [`Event::StatesReplaced`] then. A request that Home Assistant refuses ends the connection.
    ///
    /// # Errors
    ///
    /// [`RequestError::NotReady`], [`RequestError::Busy`] or [`RequestError::ConnectionEnded`] if
    /// nothing was sent
    pub async fn get_states(&self, key: Key, entity_ids: Vec<String>) -> Result<(), RequestError> {
        self.order(Command::GetStates { key, entity_ids }).await
    }

    /// Calls a service for an entity. Whether it succeeds is not reported.
    ///
    /// While Home Assistant does not take messages, a call waits. It is dropped if it could not be
    /// sent within 5 seconds.
    ///
    /// # Errors
    ///
    /// [`RequestError::NotReady`], [`RequestError::Busy`] or [`RequestError::ConnectionEnded`] if
    /// nothing was sent
    pub async fn call_service(
        &self,
        domain: impl Into<String>,
        service: impl Into<String>,
        entity_id: impl Into<String>,
        data: Option<Fields>,
    ) -> Result<(), RequestError> {
        let command = Command::CallService {
            domain: domain.into(),
            service: service.into(),
            entity_id: entity_id.into(),
            data,
        };
        self.order(command).await
    }

    /// Changes the name of the Remote, which the Unfolded Circle component of Home Assistant gets.
    /// It can be changed at any time before the end of the connection.
    ///
    /// # Errors
    ///
    /// [`RequestError::Busy`] or [`RequestError::ConnectionEnded`]. Nothing has changed then.
    pub async fn set_remote_name(&self, name: impl Into<String>) -> Result<(), RequestError> {
        self.order(Command::SetRemoteName(name.into())).await
    }

    /// Changes the entities whose changes are reported: those the Remotes use. It can be done at any
    /// time before the end of the connection.
    ///
    /// With the Unfolded Circle component of Home Assistant, the component gets them each time.
    ///
    /// Without it, the client subscribes to them, and [`Event::FirstStates`] has their states. Such
    /// an event with the returned revision or a greater one is for this set. If the set is the same
    /// for Home Assistant as the one before, nothing is sent, and the revision is the one before,
    /// whose event may have come already. The order, a second mention and an identifier that is not
    /// in the form of Home Assistant make no difference.
    ///
    /// # Errors
    ///
    /// [`RequestError::Busy`] or [`RequestError::ConnectionEnded`]. Nothing has changed then.
    pub async fn set_subscribed_entities(
        &self,
        entities: UsedEntities,
    ) -> Result<Revision, RequestError> {
        let command = Command::SetSubscribedEntities(entities);
        let revision = self.ask(command).await?;
        Ok(Revision::from_value(&revision))
    }

    /// Asks for the current states of the used entities again, without the component:
    /// [`Event::FirstStates`] with the returned revision or a greater one has them.
    ///
    /// Nothing is sent if first states are on their way already: then those are the answer. Nothing
    /// is sent either if no entity is used, or with the component, which is asked with
    /// [`get_states`](Self::get_states).
    ///
    /// # Errors
    ///
    /// [`RequestError::ConnectionEnded`]
    pub async fn resubscribe(&self) -> Result<Revision, RequestError> {
        let revision = self.ask(Command::Resubscribe).await?;
        Ok(Revision::from_value(&revision))
    }

    /// Sends a message of this type with these members, and waits for the content of its result, at
    /// most as long as `limit`.
    ///
    /// Do not wait for it in the code that reads the [`Events`]: while they are not read, the
    /// client may not read the answer either, and the request ends with
    /// [`RequestError::Timeout`]. This holds for [`unsubscribe`](Self::unsubscribe) as well, and
    /// for no other request.
    ///
    /// # Errors
    ///
    /// Any [`RequestError`]
    pub async fn request(
        &self,
        kind: impl Into<String>,
        fields: Fields,
        limit: Duration,
    ) -> Result<Value, RequestError> {
        let command = Command::Request {
            kind: kind.into(),
            fields,
            limit,
        };
        self.ask(command).await
    }

    /// Sends a message of this type that starts a subscription, such as `assist_pipeline/run`. What
    /// happens with it comes as [`Event::Subscription`] with this key: first that it has started
    /// or was refused, then its events. An answer that does not come within `limit` counts as
    /// refused.
    ///
    /// It goes on until [`unsubscribe`](Self::unsubscribe) or [`forget`](Self::forget). The client
    /// never ends it by itself, whatever its events say.
    ///
    /// # Errors
    ///
    /// [`RequestError::NotReady`], [`RequestError::Busy`] or [`RequestError::ConnectionEnded`] if
    /// nothing was sent. There is no event then.
    pub async fn subscribe(
        &self,
        key: Key,
        kind: impl Into<String>,
        fields: Fields,
        limit: Duration,
    ) -> Result<(), RequestError> {
        let command = Command::Subscribe {
            key,
            kind: kind.into(),
            fields,
            limit,
        };
        self.order(command).await
    }

    /// Ends a subscription with `unsubscribe_events`, and waits for the result as
    /// [`request`](Self::request) does. Events of the subscription that the client has not read yet
    /// are not reported any more. Without such a subscription nothing is sent.
    ///
    /// # Errors
    ///
    /// Any [`RequestError`]. The subscription stays if nothing was sent.
    pub async fn unsubscribe(&self, key: Key, limit: Duration) -> Result<(), RequestError> {
        self.order(Command::Unsubscribe { key, limit }).await
    }

    /// Ignores a subscription from now on, without telling Home Assistant.
    ///
    /// # Errors
    ///
    /// [`RequestError::ConnectionEnded`]: then the subscription is gone as well.
    pub async fn forget(&self, key: Key) -> Result<(), RequestError> {
        self.order(Command::Forget(key)).await
    }

    /// Sends audio of a voice session: a binary message with the byte `handler`, which the event
    /// `run-start` names, and the data. Without data it is the end of the audio.
    ///
    /// It never waits for a place in a queue: audio that comes late is of no use.
    ///
    /// # Errors
    ///
    /// [`RequestError::NotReady`], [`RequestError::Busy`] or [`RequestError::ConnectionEnded`] if
    /// nothing was sent
    pub async fn send_audio(&self, handler: u8, data: &[u8]) -> Result<(), RequestError> {
        let (reply, answer) = oneshot::channel();
        let command = Command::Audio(Message::audio(handler, data));
        let sent = self.0.inbox.try_send(Request { command, reply });
        sent.map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => RequestError::Busy,
            mpsc::error::TrySendError::Closed(_) => RequestError::ConnectionEnded,
        })?;
        answered(answer).await.map(drop)
    }

    /// Closes the connection, or ends the attempt. Returns at once; what was requested before is
    /// still sent. [`Event::Ended`] follows.
    pub fn close(&self) {
        self.0.close.notify_one();
    }

    /// Waits until the connection has ended, for whatever reason, and nothing is done any more.
    ///
    /// Only the transport may still wait for Home Assistant to confirm the close, at most 5 seconds
    /// and only as long as the Tokio runtime runs.
    pub async fn closed(&self) {
        let mut gone = self.0.gone.clone();
        while gone.changed().await.is_ok() {}
    }

    /// Hands a command to the task, and waits for its answer.
    async fn ask(&self, command: Command) -> Result<Value, RequestError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.0.inbox.send(Request { command, reply }).await;
        sent.map_err(|_| RequestError::ConnectionEnded)?;
        answered(answer).await
    }

    /// As [`ask`](Self::ask), for a command whose answer has no content.
    async fn order(&self, command: Command) -> Result<(), RequestError> {
        self.ask(command).await.map(drop)
    }
}

async fn answered(
    answer: oneshot::Receiver<Result<Value, RequestError>>,
) -> Result<Value, RequestError> {
    // Without an answer the task is gone, and with it the connection.
    answer.await.unwrap_or(Err(RequestError::ConnectionEnded))
}

/// What happens on a connection, in the order it happened.
///
/// Read them all the time: while too many wait, the client reads nothing more from Home Assistant.
/// This loses no event, but in the end the heartbeat fails, or Home Assistant ends the connection.
/// For the same reason, the code that reads them must not wait for a
/// [`request`](HaClient::request) itself.
///
/// Dropping them closes the connection, as [`HaClient::close`] does: nobody would learn of a change
/// or of the end.
#[derive(Debug)]
pub struct Events {
    waiting: mpsc::Receiver<Event>,
    /// The reason of the end has a place of its own: it is there also when nobody reads.
    end: Option<oneshot::Receiver<EndReason>>,
}

impl Events {
    /// Waits for the next event. [`Event::Ended`] is the last one, and `None` follows. Only when
    /// the Tokio runtime of the client is gone, `None` comes without it.
    ///
    /// No event is lost if the future is dropped.
    pub async fn recv(&mut self) -> Option<Event> {
        if let Some(event) = self.waiting.recv().await {
            return Some(event);
        }
        // The task has given the reason before it let go of the events.
        let reason = self.end.take()?.try_recv().ok()?;
        Some(Event::Ended(reason))
    }
}

/// The write the transport is busy with.
type Writing = Pin<Box<dyn Future<Output = Result<(), ucr_ws_client::Error>> + Send>>;

/// The task of a connection. It ends with the connection.
struct Task {
    machine: Machine,
    trace_incoming: bool,
    trace_outgoing: bool,
    transport: WsClient,
    incoming: WsEvents,
    writing: Option<Writing>,
    /// Why a write failed. The transport tells the reason of the end, but not while nothing is taken
    /// from it.
    write_failed: Option<Loss>,
    inbox: mpsc::Receiver<Request>,
    close: Arc<Notify>,
    last_ticket: Ticket,
    /// Where the answers of the commands go that are not resolved yet.
    replies: HashMap<Ticket, Reply>,
    events: mpsc::Sender<Event>,
    /// Events for which the channel had no place. While there are some, nothing more is taken from
    /// the transport.
    backlog: VecDeque<Event>,
    /// Taken when the connection is over.
    end: Option<oneshot::Sender<EndReason>>,
    /// Dropped with the task, which tells the handles.
    _gone: watch::Sender<()>,
}

/// Why the task has something to do.
enum Wake {
    Close,
    Request(Request),
    Written(Result<(), ucr_ws_client::Error>),
    /// The owner has taken an event.
    Room,
    Transport(Option<WsEvent>),
    Deadline,
}

impl Task {
    async fn run(mut self) {
        // Its result is reported by the events as well.
        drop(self.transport.connect());
        while self.end.is_some() {
            if !self.backlog.is_empty()
                && let Some(loss) = self.write_failed.take()
            {
                self.handle(Input::Ended(Gone::Lost(loss)));
                continue;
            }
            match self.wait().await {
                Wake::Close => self.on_close(),
                Wake::Request(request) => self.on_request(request),
                Wake::Written(Ok(())) => self.handle(Input::Written),
                Wake::Written(Err(error)) => {
                    self.write_failed = Some(Loss::Failed(error.to_string()));
                }
                Wake::Room => {}
                Wake::Transport(event) => {
                    if let Some(input) = self.input_of(event) {
                        self.handle(input);
                    }
                }
                Wake::Deadline => self.handle(Input::Tick),
            }
        }
        // The close handshake goes on without this task.
        drop(self.transport.stop());
    }

    async fn wait(&mut self) -> Wake {
        let deadline = self.machine.deadline().map(Instant::from_std);
        let backlog = !self.backlog.is_empty();
        tokio::select! {
            // In this order. An event comes before the deadline: it can be the answer that the
            // heartbeat waits for.
            biased;
            () = self.close.notified() => Wake::Close,
            () = self.events.closed() => Wake::Close,
            // `None` when every handle is dropped, which `close` tells as well.
            Some(request) = self.inbox.recv() => Wake::Request(request),
            result = written(&mut self.writing) => Wake::Written(result),
            () = deliver(&self.events, &mut self.backlog), if backlog => Wake::Room,
            event = self.incoming.recv(), if !backlog => Wake::Transport(event),
            () = until(deadline) => Wake::Deadline,
        }
    }

    /// Closes the connection, after the requests that were made before.
    fn on_close(&mut self) {
        self.inbox.close();
        while let Ok(request) = self.inbox.try_recv() {
            self.on_request(request);
        }
        self.handle(Input::CloseRequested);
    }

    fn on_request(&mut self, Request { command, reply }: Request) {
        // A subscription that is not confirmed and a states request that is replaced end with an
        // event, also while no event is taken. Without this, an owner that asks and never reads
        // would fill the memory.
        let has_event = matches!(
            command,
            Command::Subscribe { .. } | Command::GetStates { .. }
        );
        if has_event && self.backlog.len() >= MAX_SUBSCRIPTIONS {
            // Fails when the caller has gone away, here and below.
            let _ = reply.send(Err(RequestError::Busy));
            return;
        }
        self.last_ticket += 1;
        self.replies.insert(self.last_ticket, reply);
        self.handle(Input::Command(self.last_ticket, command));
    }

    /// Tells the core what happened, and does what it says.
    fn handle(&mut self, input: Input) {
        for output in self.machine.handle(input, Instant::now().into_std()) {
            match output {
                Output::Send(message) => self.send(message),
                Output::Close { code, reason } => drop(self.transport.close(code, reason)),
                Output::Resolve { ticket, result } => {
                    if let Some(reply) = self.replies.remove(&ticket) {
                        let _ = reply.send(result);
                    }
                }
                Output::Emit(event) => self.emit(event),
                Output::End(reason) => {
                    let text = "The connection to Home Assistant has ended";
                    match &reason {
                        EndReason::HeartbeatTimeout | EndReason::Protocol(_) => {
                            error!("{text}: {reason}");
                        }
                        EndReason::Unreachable(_) | EndReason::Lost(Loss::Failed(_)) => {
                            warn!("{text}: {reason}");
                        }
                        _ => info!("{text}: {reason}"),
                    }
                    if let Some(end) = self.end.take() {
                        let _ = end.send(reason);
                    }
                }
            }
        }
    }

    /// Hands a message to the transport. The order of these calls is the order on the connection.
    fn send(&mut self, message: Message) {
        if self.trace_outgoing {
            debug!("<- {}", message.for_log());
        } else {
            debug!("<- {}", message.kind());
        }
        self.writing = Some(match message.into_frame() {
            Frame::Text(text) => Box::pin(self.transport.send_text(text)),
            Frame::Binary(data) => Box::pin(self.transport.send_binary(data)),
        });
    }

    fn emit(&mut self, event: Event) {
        // Not past the ones that wait.
        if !self.backlog.is_empty() {
            self.backlog.push_back(event);
        } else if let Err(mpsc::error::TrySendError::Full(event)) = self.events.try_send(event) {
            self.backlog.push_back(event);
        }
    }

    /// What an event of the transport is for the core.
    fn input_of(&self, event: Option<WsEvent>) -> Option<Input> {
        let input = match event {
            Some(WsEvent::Connected) => Input::Opened,
            Some(WsEvent::Text(text)) => {
                if self.trace_incoming {
                    debug!("-> {text}");
                }
                Input::Text(text)
            }
            Some(WsEvent::Binary(_)) => Input::Binary,
            Some(WsEvent::Error(error)) => Input::AttemptFailed(connect_error(error)),
            Some(WsEvent::Closed(reason)) => Input::Ended(gone(reason)),
            // The transport has stopped without a word.
            None => Input::Ended(Gone::Lost(Loss::StreamEnded)),
            // `Disconnected` and `ReconnectExhausted` follow one of the others.
            Some(_) => return None,
        };
        Some(input)
    }
}

/// Waits until the message is written. Without one it waits forever.
async fn written(writing: &mut Option<Writing>) -> Result<(), ucr_ws_client::Error> {
    let Some(write) = writing else {
        return std::future::pending().await;
    };
    let result = write.await;
    *writing = None;
    result
}

/// Waits until the owner takes an event again, and gives the first of the backlog to the channel.
async fn deliver(events: &mpsc::Sender<Event>, backlog: &mut VecDeque<Event>) {
    // Fails when the owner has dropped the events, which is a wake-up of its own.
    if let Ok(place) = events.reserve().await
        && let Some(event) = backlog.pop_front()
    {
        place.send(event);
    }
}

async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

fn connect_error(error: ucr_ws_client::Error) -> ConnectError {
    match error {
        ucr_ws_client::Error::ConnectTimeout => ConnectError::Timeout,
        ucr_ws_client::Error::Tls(text) => ConnectError::Tls(text),
        ucr_ws_client::Error::Http { status } => ConnectError::Http(status),
        ucr_ws_client::Error::Io { kind, message } => ConnectError::Io { kind, message },
        other => ConnectError::Other(other.to_string()),
    }
}

fn gone(reason: DisconnectReason) -> Gone {
    match reason {
        DisconnectReason::ClosedLocally => Gone::ClosedLocally,
        DisconnectReason::KeepAliveTimeout => Gone::KeepAlive,
        DisconnectReason::StreamEnded => Gone::Lost(Loss::StreamEnded),
        DisconnectReason::ClosedByServer { code, reason } => {
            Gone::Lost(Loss::ByServer { code, reason })
        }
        DisconnectReason::Error(error) => Gone::Lost(Loss::Failed(error.to_string())),
        // The transport may get further reasons.
        other => Gone::Lost(Loss::Failed(format!("{other:?}"))),
    }
}
