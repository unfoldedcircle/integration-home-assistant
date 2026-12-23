// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the clients did, in the order the server saw it.

use serde_json::Value;

/// One thing a client did, or that happened to its connection.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The number of the connection, counted from 1. It is 0 for a refused one.
    pub connection: usize,
    /// What happened.
    pub activity: Activity,
}

/// What a client did.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Activity {
    /// A connection was refused before its WebSocket handshake.
    Refused,
    /// A WebSocket connection was opened.
    Opened,
    /// The client sent the right token. The token itself is not recorded.
    Authenticated,
    /// The client sent another token, or a first message that is no authentication.
    Rejected,
    /// A message, without the value of an `access_token`.
    Message(Value),
    /// A text that is not JSON.
    Unreadable(String),
    /// A binary message: the audio of a voice session.
    Binary {
        /// The first byte. An empty message has none.
        handler: Option<u8>,
        /// The size without the first byte.
        size: usize,
    },
    /// A WebSocket ping frame.
    PingFrame,
    /// The connection is over.
    Ended(End),
}

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum End {
    /// The client sent a close frame, with this code if it named one.
    ByClient(Option<u16>),
    /// The server sent a close frame with this code.
    ByServer(u16),
    /// The server dropped the connection without a close frame, because the test asked for it.
    Dropped,
    /// The connection broke: no close frame of either side.
    Lost,
}

impl Entry {
    /// The message, if it is one of this type.
    pub fn message(&self, kind: &str) -> Option<&Value> {
        match &self.activity {
            Activity::Message(message) if message["type"] == kind => Some(message),
            _ => None,
        }
    }
}

/// The entries, and which of them a test has already waited for.
#[derive(Debug, Default)]
pub(crate) struct Record {
    entries: Vec<(Entry, bool)>,
}

impl Record {
    pub(crate) fn push(&mut self, connection: usize, activity: Activity) {
        let entry = Entry {
            connection,
            activity,
        };
        self.entries.push((entry, false));
    }

    pub(crate) fn entries(&self) -> Vec<Entry> {
        self.entries
            .iter()
            .map(|(entry, _)| entry.clone())
            .collect()
    }

    /// The entries that were not taken before, with their positions.
    pub(crate) fn untaken(&self) -> Vec<(usize, Entry)> {
        let entries = self.entries.iter().enumerate();
        entries
            .filter(|(_, (_, taken))| !taken)
            .map(|(position, (entry, _))| (position, entry.clone()))
            .collect()
    }

    /// Takes an entry. Says whether it was still there.
    pub(crate) fn take(&mut self, position: usize) -> bool {
        let (_, taken) = &mut self.entries[position];
        !std::mem::replace(taken, true)
    }

    /// Counts everything so far as taken.
    pub(crate) fn skip(&mut self) {
        for (_, taken) in &mut self.entries {
            *taken = true;
        }
    }
}

/// The message without a token, so that no test prints one.
pub(crate) fn redacted(message: &Value) -> Value {
    let mut message = message.clone();
    if let Some(token) = message.get_mut("access_token") {
        *token = "**redacted**".into();
    }
    message
}
