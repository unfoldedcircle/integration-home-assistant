// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! A simulated Home Assistant for tests, with and without its Unfolded Circle component.
//!
//! [`FakeHa`] is a WebSocket server on the loopback interface. It answers the messages the driver
//! uses in the form and the order of Home Assistant, and sends the events that follow. A test says
//! what Home Assistant has, makes things go wrong, and waits for what the client sends:
//!
//! ```
//! use fake_ha::{Answer, FakeHa};
//! use serde_json::json;
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() {
//! let ha = FakeHa::start().await;
//! ha.set_state("light.kitchen", "on", json!({"brightness": 120}));
//! ha.answer_once("get_states", Answer::error("unknown_error", "Something went wrong"));
//! // Connect a client to `ha.url()` with the token `FakeHa::TOKEN`, then:
//! // let request = ha.expect_message("get_states").await;
//! # assert!(ha.url().ends_with("/api/websocket"));
//! # }
//! ```
//!
//! # What it follows
//!
//! Home Assistant 2026.12.3 and the component hass-unfoldedcircle 2.3.6, read in their sources. The
//! table in `design.md` of the OpenSpec change `ha-simulation` has every message. When one of them
//! changes, change this crate first.
//!
//! It is no Home Assistant: a service call changes no state, there are no users, and a message that is
//! not in the table is an unknown command.
//!
//! # Time
//!
//! The crate has no timer apart from the limit of [`FakeHa::expect`]. An answer that comes late is one
//! the test [holds](FakeHa::hold) and [releases](FakeHa::release). With paused Tokio time, use
//! [`FakeHa::serve`] and a stream in memory: while a client waits for a real socket, Tokio moves the
//! paused clock on, and its timeouts fire. The limit of [`FakeHa::expect`] is Tokio time as well: to wait
//! for something the client does after more than 5 seconds, advance the clock first.

mod assist;
mod component;
mod entities;
mod fault;
mod media;
mod players;
mod record;
mod registry;
mod schema;
mod server;
mod tls;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;

pub use crate::assist::{Pipeline, Run, Stage, VoiceScript};
pub use crate::fault::Answer;
pub use crate::media::MediaItem;
pub use crate::record::{Activity, End, Entry};
pub use crate::registry::RegistryEntry;
use crate::server::{Shared, State};

/// How long [`FakeHa::expect`] waits.
const EXPECT_LIMIT: Duration = Duration::from_secs(5);

/// A simulated Home Assistant. Dropping it ends the server and its connections.
#[derive(Debug)]
pub struct FakeHa {
    shared: Arc<Shared>,
    address: SocketAddr,
    tls: bool,
}

/// Starts a [`FakeHa`].
#[derive(Debug, Clone)]
pub struct FakeHaBuilder {
    token: String,
    version: String,
    component: bool,
    tls: bool,
}

impl FakeHaBuilder {
    /// The access token to accept, instead of [`FakeHa::TOKEN`].
    #[must_use]
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = token.into();
        self
    }

    /// The version Home Assistant names.
    #[must_use]
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    /// With the Unfolded Circle component.
    #[must_use]
    pub fn component(mut self) -> Self {
        self.component = true;
        self
    }

    /// With TLS, and a certificate made for this server that nobody trusts.
    #[must_use]
    pub fn tls(mut self) -> Self {
        self.tls = true;
        self
    }

    /// Listens on a free port of the loopback interface.
    ///
    /// # Panics
    ///
    /// When there is no port to listen on.
    pub async fn start(self) -> FakeHa {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("a free port on the loopback interface");
        let address = listener.local_addr().expect("the address of the listener");
        let tls = self.tls.then(tls::acceptor);
        let state = State::new(self.token, self.version, self.component);
        let shared = Arc::new(Shared::new(state));
        tokio::spawn(server::listen(shared.clone(), listener, tls));
        FakeHa {
            shared,
            address,
            tls: self.tls,
        }
    }
}

impl FakeHa {
    /// The access token it accepts, unless a test sets another one.
    pub const TOKEN: &str = "test-token";

    /// Starts Home Assistant without the component, without entities, and with the token
    /// [`TOKEN`](Self::TOKEN).
    pub async fn start() -> Self {
        Self::builder().start().await
    }

    /// Starts it with other settings.
    pub fn builder() -> FakeHaBuilder {
        FakeHaBuilder {
            token: Self::TOKEN.to_owned(),
            version: "2026.12.3".to_owned(),
            component: false,
            tls: false,
        }
    }

    /// The address for a client.
    pub fn url(&self) -> String {
        let scheme = if self.tls { "wss" } else { "ws" };
        format!("{scheme}://{}{}", self.address, server::PATH)
    }

    /// Serves a client over this stream as well, such as one half of [`tokio::io::duplex`].
    pub fn serve<S>(&self, stream: S)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        tokio::spawn(server::connection(self.shared.clone(), stream));
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.state()
    }
}

/// What the clients did.
impl FakeHa {
    /// Everything so far, in order.
    pub fn record(&self) -> Vec<Entry> {
        self.state().record.entries()
    }

    /// Every message of this type so far.
    pub fn messages(&self, kind: &str) -> Vec<Value> {
        let record = self.record();
        let messages = record.iter().filter_map(|entry| entry.message(kind));
        messages.cloned().collect()
    }

    /// Waits for the first entry that matches and was not returned before, and returns it. `what`
    /// names it for the message of a failure.
    ///
    /// # Panics
    ///
    /// When there is none within 5 seconds. The message lists what the clients did.
    pub async fn expect(&self, what: &str, matches: impl Fn(&Entry) -> bool) -> Entry {
        let search = async {
            loop {
                let mut recorded = std::pin::pin!(self.shared.recorded.notified());
                // From here on no entry is missed.
                recorded.as_mut().enable();
                let untaken = self.state().record.untaken();
                for (position, entry) in untaken {
                    if matches(&entry) && self.state().record.take(position) {
                        return entry;
                    }
                }
                recorded.await;
            }
        };
        match tokio::time::timeout(EXPECT_LIMIT, search).await {
            Ok(entry) => entry,
            Err(_) => {
                let record = self.record();
                let lines: Vec<String> = record.iter().map(|entry| format!("{entry:?}")).collect();
                panic!(
                    "Home Assistant did not get: {what}. It got:\n{}",
                    lines.join("\n")
                );
            }
        }
    }

    /// Waits for a message of this type.
    ///
    /// # Panics
    ///
    /// As [`expect`](Self::expect).
    pub async fn expect_message(&self, kind: &str) -> Value {
        let entry = self.expect(kind, |entry| entry.message(kind).is_some());
        match entry.await.activity {
            Activity::Message(message) => message,
            other => unreachable!("{other:?} is no message"),
        }
    }

    /// Waits until a client has authenticated, and returns the number of its connection.
    ///
    /// # Panics
    ///
    /// As [`expect`](Self::expect).
    pub async fn expect_client(&self) -> usize {
        let entry = self.expect("an authentication", |entry| {
            entry.activity == Activity::Authenticated
        });
        entry.await.connection
    }

    /// Waits until a connection has ended, and returns how.
    ///
    /// # Panics
    ///
    /// As [`expect`](Self::expect).
    pub async fn expect_end(&self) -> End {
        let entry = self.expect("the end of a connection", |entry| {
            matches!(entry.activity, Activity::Ended(_))
        });
        match entry.await.activity {
            Activity::Ended(end) => end,
            other => unreachable!("{other:?} is no end"),
        }
    }

    /// Counts everything so far as returned: the next [`expect`](Self::expect) waits for something
    /// new.
    pub fn skip_record(&self) {
        self.state().record.skip();
    }
}

impl Drop for FakeHa {
    fn drop(&mut self) {
        self.shared.stopped.send_replace(true);
    }
}
