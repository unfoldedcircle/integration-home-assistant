// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! A client of the Home Assistant WebSocket API, with and without the Unfolded Circle component of
//! Home Assistant.
//!
//! [`connect`] makes one connection. The [`HaClient`] asks for something on it, the [`Events`] tell
//! what happens on it, until it ends with a [reason](EndReason). A client does not connect again:
//! its owner starts a new one.
//!
//! ```no_run
//! use ha_client::{Config, ConfigError, Event};
//!
//! # async fn example(config: Config) -> Result<(), ConfigError> {
//! let (client, mut events) = ha_client::connect(config)?;
//! while let Some(event) = events.recv().await {
//!     match event {
//!         Event::Ready { .. } => {
//!             // The answer is an event as well, in its order among the changes.
//!             let _ = client.get_states(client.new_key(), Vec::new()).await;
//!         }
//!         Event::StateChanged { entity, .. } => println!("{} has changed", entity.entity_id),
//!         Event::Ended(reason) => println!("{reason}, try again: {}", reason.may_retry()),
//!         _ => {}
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # How it is built
//!
//! Every decision of the protocol is in the private module `core`, which has no input or output of
//! its own and gets the time from its caller (ADR 0005). A thin Tokio layer executes what it
//! decides, with `ucr-ws-client` as the WebSocket transport.
//!
//! # Bounds
//!
//! | What | Limit | When it is exceeded |
//! |---|---|---|
//! | A received message | [`Config::max_message_size`] | The connection ends as [`Loss::Failed`] |
//! | A connection attempt | [`Config::connect_timeout`] | [`ConnectError::Timeout`] |
//! | Requests on their way to the client | 64 | The call waits, [`HaClient::send_audio`] is [`RequestError::Busy`] |
//! | Events for the owner | 64, and 64 more in the transport | Nothing more is read from Home Assistant |
//! | Messages that wait to be sent | 256 | [`RequestError::Busy`] |
//! | The wait of a service call to be sent | 5 seconds | It is dropped, with a warning in the log |
//! | Requests that wait for a result | 64, with the subscriptions that are not confirmed | [`RequestError::Busy`] |
//! | The wait for a result | The limit the caller names | [`RequestError::Timeout`], the connection stays |
//! | Subscriptions | 16 | [`RequestError::Busy`] |
//! | Repeats of the request for the component | 7, in 11 minutes | It is asked for with a states request, and when Home Assistant has loaded it |
//! | The wait for the first states of the used entities | 60 seconds | The subscription is ended and sent again |
//! | The close handshake | 5 seconds | The transport drops the connection |

mod client;
mod config;
mod core;
mod error;

pub use crate::client::{Events, HaClient, connect};
pub use crate::config::{AccessToken, Config};
pub use crate::core::{
    EntityState, Event, Fields, Heartbeat, Key, Revision, ShortChange, ShortEvent, ShortStates,
    Update, UsedEntities,
};
pub use crate::error::{ConfigError, ConnectError, EndReason, Loss, ProtocolError, RequestError};
