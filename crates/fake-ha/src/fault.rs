// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What goes wrong because a test asks for it.

use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::Frame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::{Data, OpCode};

use crate::FakeHa;
use crate::server::Out;

/// The answer to one type of message, in the place of the one Home Assistant would give.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Answer {
    /// A successful result with this content.
    Result(Value),
    /// A failed result.
    Error {
        /// The code, such as `unknown_error`.
        code: String,
        /// The text for a person.
        message: String,
    },
    /// No answer at all.
    Silence,
}

impl Answer {
    /// A failed result with this code and text.
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Error {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// An answer a test has set.
#[derive(Debug)]
pub(crate) struct Scripted {
    pub(crate) kind: String,
    pub(crate) answer: Answer,
    pub(crate) once: bool,
}

/// A request whose answer waits for the test.
#[derive(Debug)]
pub(crate) struct Held {
    pub(crate) connection: usize,
    pub(crate) message: Value,
}

/// Faults of single messages.
impl FakeHa {
    /// Gives this answer to the next message of the type, also when another one is set for all of
    /// them. Several are used one after the other.
    pub fn answer_once(&self, kind: &str, answer: Answer) {
        self.script(kind, answer, true);
    }

    /// Gives this answer to every message of the type, until another one is set or
    /// [`answer_normally`](Self::answer_normally).
    pub fn answer_always(&self, kind: &str, answer: Answer) {
        let mut state = self.state();
        state.scripted.retain(|s| s.once || s.kind != kind);
        drop(state);
        self.script(kind, answer, false);
    }

    fn script(&self, kind: &str, answer: Answer, once: bool) {
        self.state().scripted.push(Scripted {
            kind: kind.to_owned(),
            answer,
            once,
        });
    }

    /// Answers the messages of this type as Home Assistant does again.
    pub fn answer_normally(&self, kind: &str) {
        self.state()
            .scripted
            .retain(|scripted| scripted.kind != kind);
    }

    /// Keeps the messages of this type unanswered until [`release`](Self::release). Other messages
    /// are answered meanwhile. With `auth` a client waits for the answer to its access token.
    pub fn hold(&self, kind: &str) {
        self.state().holds.insert(kind.to_owned());
    }

    /// Answers the held messages of this type with what Home Assistant has now, and holds no
    /// further ones.
    pub fn release(&self, kind: &str) {
        let mut state = self.state();
        state.holds.remove(kind);
        let (released, held): (Vec<Held>, Vec<Held>) = std::mem::take(&mut state.held)
            .into_iter()
            .partition(|held| held.message["type"] == kind);
        state.held = held;
        for held in released {
            if kind == "auth" {
                state.authenticate(held.connection, &held.message);
            } else {
                state.answer(held.connection, &held.message);
            }
        }
    }
}

/// Faults of the connection.
impl FakeHa {
    /// Refuses new connections before the WebSocket handshake, or accepts them again.
    pub fn refuse_connections(&self, refuse: bool) {
        self.state().refuse = refuse;
    }

    /// Drops every connection without a close frame, also one whose client does not read.
    pub fn drop_connections(&self) {
        self.state().drop_all();
    }

    /// Closes every connection with this code. Home Assistant uses 1000 when it stops.
    pub fn close_connections(&self, code: u16) {
        self.state().close_all(code);
    }

    /// Stays connected but neither reads nor answers, as a server that lost its network. New
    /// connections are taken and get no handshake. With `false`, it goes on where it stopped.
    pub fn go_silent(&self, silent: bool) {
        self.shared.silent.send_replace(silent);
    }

    /// Takes only this token from now on. Open connections stay.
    pub fn change_token(&self, token: impl Into<String>) {
        self.state().token = token.into();
    }
}

/// Messages a client does not expect. They go to every authenticated client.
impl FakeHa {
    /// Sends this message.
    pub fn send(&self, message: &Value) {
        self.send_text(message.to_string());
    }

    /// Sends this text, which does not have to be JSON.
    pub fn send_text(&self, text: impl Into<String>) {
        let text = text.into();
        self.send_frame(|| Message::Text(text.clone().into()));
    }

    /// Sends a binary message, which Home Assistant never does.
    pub fn send_binary(&self, data: &[u8]) {
        self.send_frame(|| Message::Binary(data.to_vec().into()));
    }

    /// Sends an event nobody subscribed to, in two frames of this size each.
    ///
    /// # Panics
    ///
    /// When the two frames are too small for the message, below 40 bytes each.
    pub fn send_in_two_frames(&self, frame_size: usize) {
        let empty = json!({"id": 999_999, "type": "event", "event": {"pad": ""}}).to_string();
        let missing = (2 * frame_size)
            .checked_sub(empty.len())
            .expect("the two frames hold the message");
        let text = empty.replacen("\"\"", &format!("\"{}\"", "x".repeat(missing)), 1);
        let (first, second) = text.split_at(frame_size);
        let frame = |text: &str, kind, last| {
            Message::Frame(Frame::message(text.to_owned(), OpCode::Data(kind), last))
        };
        self.send_frame(|| frame(first, Data::Text, false));
        self.send_frame(|| frame(second, Data::Continue, true));
    }

    fn send_frame(&self, frame: impl Fn() -> Message) {
        self.state().to_authenticated(|| Out::Send(frame()));
    }
}
