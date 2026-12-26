// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The WebSocket server: connections, the authentication, and the rules every message has to follow.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::{Notify, mpsc, watch};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

use crate::assist::{self, Assist};
use crate::component::{self, Component};
use crate::entities::{self, Entities, Subscription};
use crate::fault::{Answer, Held, Scripted};
use crate::media::{self, Media};
use crate::record::{Activity, End, Record, redacted};
use crate::registry::{self, Registry};
use crate::schema::{Kind, check};

/// The path of the WebSocket API.
pub(crate) const PATH: &str = "/api/websocket";

/// What a connection has to send.
#[derive(Debug)]
pub(crate) enum Out {
    Send(Message),
    /// A close frame. Nothing follows it.
    Close(u16),
}

/// What the handle and the connections share.
#[derive(Debug)]
pub(crate) struct Shared {
    state: Mutex<State>,
    /// Something was recorded.
    pub(crate) recorded: Notify,
    pub(crate) silent: watch::Sender<bool>,
    pub(crate) stopped: watch::Sender<bool>,
}

impl Shared {
    pub(crate) fn new(state: State) -> Self {
        Self {
            state: Mutex::new(state),
            recorded: Notify::new(),
            silent: watch::Sender::new(false),
            stopped: watch::Sender::new(false),
        }
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        // A test that fails while it holds the lock is reported by itself.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state for something a client did, and wakes the test that waits for it.
    fn with<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let result = change(&mut self.state());
        self.recorded.notify_waiters();
        result
    }
}

/// Everything Home Assistant has, and what the test has asked for.
#[derive(Debug, Default)]
pub(crate) struct State {
    pub(crate) token: String,
    pub(crate) version: String,
    pub(crate) record: Record,
    connections: BTreeMap<usize, Connection>,
    opened: usize,
    // Faults
    pub(crate) refuse: bool,
    pub(crate) scripted: Vec<Scripted>,
    pub(crate) holds: BTreeSet<String>,
    pub(crate) held: Vec<Held>,
    // Areas
    pub(crate) entities: Entities,
    /// The services for groups and volumes change the players.
    pub(crate) simulates_players: bool,
    pub(crate) registry: Registry,
    pub(crate) component: Component,
    pub(crate) media: Media,
    pub(crate) assist: Assist,
}

/// A client that is connected.
#[derive(Debug)]
struct Connection {
    out: mpsc::UnboundedSender<Out>,
    dropped: Arc<Notify>,
    authenticated: bool,
    last_id: u64,
    subscriptions: BTreeMap<u64, Subscription>,
}

impl State {
    pub(crate) fn new(token: String, version: String, component: bool) -> Self {
        let mut state = Self {
            token,
            version,
            ..Self::default()
        };
        state.component.installed = component;
        state
    }
}

/// Messages to the clients.
impl State {
    pub(crate) fn close_all(&self, code: u16) {
        for connection in self.connections.values() {
            // Fails when the connection is ending.
            let _ = connection.out.send(Out::Close(code));
        }
    }

    pub(crate) fn drop_all(&self) {
        for connection in self.connections.values() {
            connection.dropped.notify_one();
        }
    }

    pub(crate) fn to_authenticated(&self, out: impl Fn() -> Out) {
        for connection in self.connections.values().filter(|c| c.authenticated) {
            let _ = connection.out.send(out());
        }
    }

    fn to(&self, connection: usize, out: Out) {
        if let Some(connection) = self.connections.get(&connection) {
            let _ = connection.out.send(out);
        }
    }

    /// Sends a message to one client.
    pub(crate) fn send(&self, connection: usize, message: &Value) {
        let text = message.to_string();
        self.to(connection, Out::Send(Message::Text(text.into())));
    }

    /// Answers a request with success.
    pub(crate) fn result(&self, connection: usize, id: u64, result: &Value) {
        let answer = json!({"id": id, "type": "result", "success": true, "result": result});
        self.send(connection, &answer);
    }

    /// Answers a request with an error.
    pub(crate) fn error(&self, connection: usize, id: u64, code: &str, text: &str) {
        self.refuse_with(
            connection,
            &id.into(),
            &json!({"code": code, "message": text}),
        );
    }

    /// Answers a request with an error that has more members than a code and a text.
    pub(crate) fn refuse_with(&self, connection: usize, id: &Value, error: &Value) {
        let answer = json!({"id": id, "type": "result", "success": false, "error": error});
        self.send(connection, &answer);
    }

    /// Sends an event of a subscription.
    pub(crate) fn event(&self, connection: usize, id: u64, event: &Value) {
        let message = json!({"id": id, "type": "event", "event": event});
        self.send(connection, &message);
    }
}

/// The subscriptions of the clients.
impl State {
    /// Every subscription, with its connection and identifier.
    pub(crate) fn subscriptions(&self) -> impl Iterator<Item = (usize, u64, &Subscription)> {
        self.connections.iter().flat_map(|(number, connection)| {
            let subscriptions = connection.subscriptions.iter();
            subscriptions.map(|(id, subscription)| (*number, *id, subscription))
        })
    }

    pub(crate) fn subscribe(&mut self, connection: usize, id: u64, subscription: Subscription) {
        if let Some(connection) = self.connections.get_mut(&connection) {
            connection.subscriptions.insert(id, subscription);
        }
    }

    /// Ends a subscription, and returns it if there was one.
    pub(crate) fn unsubscribe(&mut self, connection: usize, id: u64) -> Option<Subscription> {
        let connection = self.connections.get_mut(&connection)?;
        connection.subscriptions.remove(&id)
    }

    /// Ends the subscriptions for which `keep` is false.
    pub(crate) fn keep_subscriptions(&mut self, keep: impl Fn(&Subscription) -> bool) {
        for connection in self.connections.values_mut() {
            connection
                .subscriptions
                .retain(|_, subscription| keep(subscription));
        }
    }
}

/// What the clients do.
impl State {
    fn open(&mut self, out: mpsc::UnboundedSender<Out>, dropped: Arc<Notify>) -> usize {
        self.opened += 1;
        let number = self.opened;
        let connection = Connection {
            out,
            dropped,
            authenticated: false,
            last_id: 0,
            subscriptions: BTreeMap::new(),
        };
        self.connections.insert(number, connection);
        self.record.push(number, Activity::Opened);
        let hello = json!({"type": "auth_required", "ha_version": self.version});
        self.send(number, &hello);
        number
    }

    fn close(&mut self, connection: usize, end: End) {
        self.connections.remove(&connection);
        self.held.retain(|held| held.connection != connection);
        self.assist.disconnected(connection);
        self.record.push(connection, Activity::Ended(end));
    }

    /// A text message of a client: a message, or a list of messages.
    fn text(&mut self, connection: usize, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            let activity = Activity::Unreadable(text.to_owned());
            self.record.push(connection, activity);
            self.to(connection, Out::Close(1000));
            return;
        };
        let authenticated = self
            .connections
            .get(&connection)
            .is_some_and(|connection| connection.authenticated);
        match message {
            message if !authenticated && self.holds.contains("auth") => {
                self.held.push(Held {
                    connection,
                    message,
                });
            }
            message if !authenticated => self.authenticate(connection, &message),
            Value::Array(messages) => {
                for message in &messages {
                    self.message(connection, message);
                }
            }
            message => self.message(connection, &message),
        }
    }

    pub(crate) fn authenticate(&mut self, number: usize, message: &Value) {
        let problem = if message["type"] != "auth" {
            Some("not a valid value for dictionary value @ data['type']".to_owned())
        } else if message.get("id").is_some() {
            Some("extra keys not allowed @ data['id']".to_owned())
        } else {
            check(message, &[], &[("access_token", Kind::Text)]).err()
        };
        let problem = if let Some(problem) = problem {
            Some(format!("Auth message incorrectly formatted: {problem}"))
        } else if message["access_token"].as_str() != Some(self.token.as_str()) {
            Some("Invalid access token or password".to_owned())
        } else {
            None
        };
        if let Some(problem) = problem {
            self.record.push(number, Activity::Rejected);
            let answer = json!({"type": "auth_invalid", "message": problem});
            self.send(number, &answer);
            self.to(number, Out::Close(1000));
            return;
        }
        if let Some(connection) = self.connections.get_mut(&number) {
            connection.authenticated = true;
        }
        self.record.push(number, Activity::Authenticated);
        let answer = json!({"type": "auth_ok", "ha_version": self.version});
        self.send(number, &answer);
    }

    /// A message after the authentication.
    fn message(&mut self, number: usize, message: &Value) {
        let activity = Activity::Message(redacted(message));
        self.record.push(number, activity);
        let id = message.get("id").and_then(Value::as_u64).unwrap_or(0);
        let kind = message.get("type").and_then(Value::as_str).unwrap_or("");
        if id == 0 || kind.is_empty() {
            let no_object = json!(0);
            let id = match message {
                Value::Object(members) => members.get("id").unwrap_or(&Value::Null),
                _ => &no_object,
            };
            let text = "Message incorrectly formatted.";
            let error = json!({"code": "invalid_format", "message": text});
            self.refuse_with(number, id, &error);
            return;
        }
        let known = self.knows(kind) || self.is_scripted(kind);
        let Some(connection) = self.connections.get_mut(&number) else {
            return;
        };
        if id <= connection.last_id {
            let text = "Identifier values have to increase.";
            self.error(number, id, "id_reuse", text);
        } else if !known {
            // The identifier does not count as used.
            self.error(number, id, "unknown_command", "Unknown command.");
        } else {
            connection.last_id = id;
            if self.holds.contains(kind) {
                self.held.push(Held {
                    connection: number,
                    message: message.clone(),
                });
            } else {
                self.answer(number, message);
            }
        }
    }

    fn is_scripted(&self, kind: &str) -> bool {
        self.scripted.iter().any(|scripted| scripted.kind == kind)
    }

    /// Whether Home Assistant has a handler for the message.
    fn knows(&self, kind: &str) -> bool {
        kind == "ping"
            || entities::MESSAGES.contains(&kind)
            || registry::MESSAGES.contains(&kind)
            || media::MESSAGES.contains(&kind)
            || assist::MESSAGES.contains(&kind)
            || (self.component.installed && component::MESSAGES.contains(&kind))
    }

    /// Answers a message with what the test has set, or else as Home Assistant does.
    pub(crate) fn answer(&mut self, connection: usize, message: &Value) {
        let id = message["id"].as_u64().unwrap_or(0);
        let kind = message["type"].as_str().unwrap_or("");
        let set = |once| {
            let mut scripted = self.scripted.iter();
            scripted.position(|s| s.kind == kind && s.once == once)
        };
        if let Some(position) = set(true).or_else(|| set(false)) {
            let answer = self.scripted[position].answer.clone();
            if self.scripted[position].once {
                self.scripted.remove(position);
            }
            match answer {
                Answer::Result(result) => self.result(connection, id, &result),
                Answer::Error { code, message } => self.error(connection, id, &code, &message),
                Answer::Silence => {}
            }
            return;
        }
        let outcome = if kind == "ping" {
            check(message, &[], &[]).map(|()| {
                self.send(connection, &json!({"id": id, "type": "pong"}));
            })
        } else if entities::MESSAGES.contains(&kind) {
            self.entity_message(connection, id, kind, message)
        } else if registry::MESSAGES.contains(&kind) {
            self.registry_message(connection, id, kind, message)
        } else if media::MESSAGES.contains(&kind) {
            self.media_message(connection, id, kind, message)
        } else if assist::MESSAGES.contains(&kind) {
            self.assist_message(connection, id, kind, message)
        } else {
            self.component_message(connection, id, kind, message)
        };
        if let Err(problem) = outcome {
            self.error(connection, id, "invalid_format", &problem);
        }
    }

    fn binary(&mut self, connection: usize, data: &[u8]) {
        let activity = Activity::Binary {
            handler: data.first().copied(),
            size: data.len().saturating_sub(1),
        };
        self.record.push(connection, activity);
        let authenticated = self.connections.get(&connection);
        let authenticated = authenticated.is_some_and(|connection| connection.authenticated);
        match data.split_first().filter(|_| authenticated) {
            None => self.to(connection, Out::Close(1000)),
            Some((handler, audio)) => self.audio(connection, *handler, audio),
        }
    }
}

/// Takes connections until the handle is dropped.
pub(crate) async fn listen(shared: Arc<Shared>, listener: TcpListener, tls: Option<TlsAcceptor>) {
    let mut stopped = shared.stopped.subscribe();
    loop {
        let stream = tokio::select! {
            _ = stopped.wait_for(|stopped| *stopped) => return,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(_) => continue,
            },
        };
        let refuse = shared.state().refuse;
        if refuse {
            shared.with(|state| state.record.push(0, Activity::Refused));
        } else {
            let shared = shared.clone();
            let Some(tls) = tls.clone() else {
                tokio::spawn(connection(shared, stream));
                continue;
            };
            tokio::spawn(async move {
                // A client that does not trust the certificate ends here.
                if let Ok(stream) = tls.accept(stream).await {
                    connection(shared, stream).await;
                }
            });
        }
    }
}

/// Serves one client until its connection ends or the handle is dropped.
pub(crate) async fn connection<S>(shared: Arc<Shared>, stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut stopped = shared.stopped.subscribe();
    tokio::select! {
        _ = stopped.wait_for(|stopped| *stopped) => {}
        () = serve(&shared, stream) => {}
    }
}

/// Refuses a handshake on another path than the one of the API.
fn check_path(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    if request.uri().path() == PATH {
        return Ok(response);
    }
    let mut refused = ErrorResponse::new(None);
    *refused.status_mut() = StatusCode::NOT_FOUND;
    Err(refused)
}

async fn serve<S>(shared: &Shared, stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut silent = shared.silent.subscribe();
    if silent.wait_for(|silent| !*silent).await.is_err() {
        return;
    }
    let Ok(socket) = tokio_tungstenite::accept_hdr_async(stream, check_path).await else {
        return;
    };
    // Reads and writes at the same time: a client may send while it does not read.
    let (mut sink, mut stream) = socket.split();
    let (sender, mut out) = mpsc::unbounded_channel();
    let dropped = Arc::new(Notify::new());
    let number = shared.with(|state| state.open(sender, dropped.clone()));
    let end = tokio::select! {
        // First what can be sent at once, then the end the test has asked for.
        biased;
        code = write(shared, &mut out, &mut sink) => {
            tokio::select! {
                () = dropped.notified() => End::Dropped,
                // The client may still have sent something before it got the close frame.
                () = async { while let Some(Ok(_)) = stream.next().await {} } => End::ByServer(code),
            }
        }
        () = dropped.notified() => End::Dropped,
        end = read(shared, number, &mut stream) => {
            if matches!(end, End::ByClient(_)) {
                // The next read sends the answer to the close frame.
                let _ = stream.next().await;
            }
            end
        }
    };
    shared.with(|state| state.close(number, end));
}

/// Sends what the connection has to send, up to a close frame. Returns the code of that.
async fn write<S>(
    shared: &Shared,
    out: &mut mpsc::UnboundedReceiver<Out>,
    sink: &mut SplitSink<WebSocketStream<S>, Message>,
) -> u16
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut silent = shared.silent.subscribe();
    loop {
        let quiet = *silent.borrow_and_update();
        let todo = tokio::select! {
            biased;
            _ = silent.changed() => continue,
            todo = out.recv(), if !quiet => todo,
        };
        let sent = match todo {
            Some(Out::Send(message)) => sink.send(message).await,
            Some(Out::Close(code)) => {
                let frame = CloseFrame {
                    code: code.into(),
                    reason: "".into(),
                };
                // A client that is gone shows at the next read.
                let _ = sink.send(Message::Close(Some(frame))).await;
                return code;
            }
            None => std::future::pending().await,
        };
        if sent.is_err() {
            // The reader finds out how the connection ended.
            std::future::pending::<()>().await;
        }
    }
}

/// Handles what the client sends, until its connection ends.
async fn read<S>(
    shared: &Shared,
    number: usize,
    stream: &mut SplitStream<WebSocketStream<S>>,
) -> End
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut silent = shared.silent.subscribe();
    loop {
        let quiet = *silent.borrow_and_update();
        let message = tokio::select! {
            biased;
            _ = silent.changed() => continue,
            message = stream.next(), if !quiet => message,
        };
        match message {
            None | Some(Err(_)) => return End::Lost,
            Some(Ok(Message::Close(frame))) => {
                return End::ByClient(frame.map(|frame| frame.code.into()));
            }
            Some(Ok(Message::Text(text))) => shared.with(|state| state.text(number, &text)),
            Some(Ok(Message::Binary(data))) => shared.with(|state| state.binary(number, &data)),
            Some(Ok(Message::Ping(_))) => {
                shared.with(|state| state.record.push(number, Activity::PingFrame));
            }
            Some(Ok(Message::Pong(_) | Message::Frame(_))) => {}
        }
    }
}
