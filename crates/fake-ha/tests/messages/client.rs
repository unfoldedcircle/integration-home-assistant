// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! A client that knows nothing about Home Assistant.

use std::time::Duration;

use fake_ha::FakeHa;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

pub struct Client<S = TcpStream> {
    pub socket: WebSocketStream<S>,
    id: u64,
}

pub async fn tcp(ha: &FakeHa) -> TcpStream {
    let url = ha.url();
    let address = url.trim_start_matches("ws://").split('/').next();
    let address = address.expect("an address");
    TcpStream::connect(address).await.expect("a connection")
}

impl Client {
    /// Connects and authenticates.
    pub async fn connect(ha: &FakeHa) -> Self {
        let mut client = Self::open(ha).await;
        client.authenticate().await;
        client
    }

    /// Connects, up to the message `auth_required`.
    pub async fn open(ha: &FakeHa) -> Self {
        Self::over(&ha.url(), tcp(ha).await).await
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    pub async fn over(url: &str, stream: S) -> Self {
        let handshake = tokio_tungstenite::client_async(url, stream).await;
        let (socket, _) = handshake.expect("a WebSocket handshake");
        let mut client = Self { socket, id: 0 };
        let hello = json!({"type": "auth_required", "ha_version": "2026.12.3"});
        assert_eq!(client.next().await, hello);
        client
    }

    pub async fn authenticate(&mut self) {
        self.send(&json!({"type": "auth", "access_token": FakeHa::TOKEN}))
            .await;
        let answer = json!({"type": "auth_ok", "ha_version": "2026.12.3"});
        assert_eq!(self.next().await, answer);
    }

    pub async fn send(&mut self, message: &Value) {
        self.send_frame(Message::text(message.to_string())).await;
    }

    pub async fn send_frame(&mut self, message: Message) {
        self.socket.send(message).await.expect("an open connection");
    }

    /// The next message, or `None` at the end of the connection.
    pub async fn next_frame(&mut self) -> Option<Message> {
        let next = tokio::time::timeout(Duration::from_secs(5), self.socket.next());
        next.await.expect("a message in time")?.ok()
    }

    pub async fn next(&mut self) -> Value {
        let message = self.next_frame().await.expect("an open connection");
        let text = message.to_text().expect("a text message");
        serde_json::from_str(text).expect("JSON")
    }

    /// The code of the close frame that comes next.
    pub async fn closed_with(&mut self) -> u16 {
        let Some(Message::Close(Some(frame))) = self.next_frame().await else {
            panic!("a close frame with a code");
        };
        // The next read sends the answer to the close frame.
        assert_eq!(self.next_frame().await, None);
        frame.code.into()
    }

    /// Sends a request with these members, without waiting. Returns its identifier.
    pub async fn ask(&mut self, kind: &str, members: Value) -> u64 {
        self.id += 1;
        let mut message = json!({"id": self.id, "type": kind});
        for (name, value) in members.as_object().expect("an object") {
            message[name] = value.clone();
        }
        self.send(&message).await;
        self.id
    }

    /// Sends a request, and returns the content of its successful result.
    pub async fn request(&mut self, kind: &str, members: Value) -> Value {
        let id = self.ask(kind, members).await;
        let mut answer = self.next().await;
        let result = answer["result"].take();
        assert_eq!(answer, result_of(id, &Value::Null));
        result
    }

    /// Sends a request that fails, and returns the code and the text.
    pub async fn refused(&mut self, kind: &str, members: Value) -> (String, String) {
        let id = self.ask(kind, members).await;
        let answer = self.next().await;
        let text = |name: &str| answer["error"][name].as_str().expect("a text").to_owned();
        let (code, message) = (text("code"), text("message"));
        assert_eq!(answer, error_of(&id.into(), &code, &message));
        (code, message)
    }

    /// The content of the next message, an event of this subscription.
    pub async fn event(&mut self, id: u64) -> Value {
        let mut message = self.next().await;
        let event = message["event"].take();
        assert_eq!(message, json!({"id": id, "type": "event", "event": null}));
        event
    }

    /// Checks that no other message came before the answer to this one.
    pub async fn nothing_more(&mut self) {
        let id = self.ask("ping", json!({})).await;
        assert_eq!(self.next().await, json!({"id": id, "type": "pong"}));
    }
}

pub fn result_of(id: u64, result: &Value) -> Value {
    json!({"id": id, "type": "result", "success": true, "result": result})
}

pub fn error_of(id: &Value, code: &str, message: &str) -> Value {
    let error = json!({"code": code, "message": message});
    json!({"id": id, "type": "result", "success": false, "error": error})
}

/// A pair as [`Client::refused`] returns it.
pub fn error(code: &str, message: &str) -> (String, String) {
    (code.to_owned(), message.to_owned())
}
