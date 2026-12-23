// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What can go wrong with a request and with a connection.

use std::io;

/// A setting of the connection cannot be used, such as an address without a host or a time limit of
/// 0. Nothing was tried.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid settings of the connection: {0}")]
pub struct ConfigError(pub(crate) String);

/// Why a request has no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    /// The connection is not authenticated yet. Nothing was sent.
    #[error("not connected to Home Assistant yet")]
    NotReady,
    /// Too much is waiting already. Nothing was sent.
    #[error("too many messages are waiting")]
    Busy,
    /// No answer came within the time limit of the request.
    #[error("no answer in time")]
    Timeout,
    /// Home Assistant refused the request.
    #[error("{code}: {message}")]
    Failed {
        /// The error code of Home Assistant, such as `not_found`. Empty if it sent none.
        code: String,
        /// The text of the error. Empty if it sent none.
        message: String,
    },
    /// The connection ended before the answer came.
    #[error("the connection ended")]
    ConnectionEnded,
}

/// Why a connection ended. It is reported once.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EndReason {
    /// It was never established.
    #[error("cannot connect: {0}")]
    Unreachable(ConnectError),
    /// Home Assistant rejected the access token.
    #[error("the access token was rejected")]
    Unauthorized,
    /// It was lost, or the server closed it.
    #[error("connection lost: {0}")]
    Lost(Loss),
    /// The heartbeat was not answered.
    #[error("the heartbeat was not answered")]
    HeartbeatTimeout,
    /// The client gave up on it because of what Home Assistant sent.
    #[error("{0}")]
    Protocol(ProtocolError),
    /// The owner of the client closed it.
    #[error("closed")]
    Closed,
}

impl EndReason {
    /// Whether another connection may succeed without a change by the user. When and how often to
    /// try is up to the caller.
    #[must_use]
    pub fn may_retry(&self) -> bool {
        !matches!(self, Self::Unauthorized | Self::Closed)
    }
}

/// Why a connection was not established.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConnectError {
    /// It took longer than the time limit.
    #[error("no connection in time")]
    Timeout,
    /// The TLS handshake failed, for example because of the certificate.
    #[error("TLS: {0}")]
    Tls(String),
    /// The server answered the WebSocket handshake with this HTTP status.
    #[error("HTTP status {0}")]
    Http(u16),
    /// The network failed, or the name of the host did not resolve.
    #[error("{message}")]
    Io {
        /// The kind of the error.
        kind: io::ErrorKind,
        /// Its text.
        message: String,
    },
    /// Anything else, such as an answer that is not the one of a WebSocket server.
    #[error("{0}")]
    Other(String),
}

/// How an established connection was lost.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Loss {
    /// The server closed it with a close frame.
    #[error("closed by the server, code {code:?} {reason}")]
    ByServer {
        /// The close code, if the frame had one.
        code: Option<u16>,
        /// The reason. Empty if the server gave none.
        reason: String,
    },
    /// It ended without a close frame.
    #[error("ended without a close")]
    StreamEnded,
    /// Reading or writing failed, for example because a message was too large.
    #[error("{0}")]
    Failed(String),
}

/// What Home Assistant sent that the client cannot go on with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    /// A text message that is no JSON object.
    #[error("Home Assistant sent a text that is no JSON object")]
    NotJson,
    /// A binary message.
    #[error("Home Assistant sent a binary message")]
    Binary,
    /// The subscription to the state changes was refused.
    #[error("Home Assistant refused the subscription to state changes")]
    SubscriptionRefused,
    /// The request for the states was refused.
    #[error("Home Assistant refused the request for states")]
    StatesRefused,
    /// All identifiers of the connection are used up.
    #[error("no identifier is left on this connection")]
    IdentifiersUsedUp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rejected_token_and_a_close_are_final() {
        assert!(!EndReason::Unauthorized.may_retry());
        assert!(!EndReason::Closed.may_retry());
        for reason in [
            EndReason::Unreachable(ConnectError::Timeout),
            EndReason::Lost(Loss::StreamEnded),
            EndReason::HeartbeatTimeout,
            EndReason::Protocol(ProtocolError::NotJson),
        ] {
            assert!(reason.may_retry(), "{reason}");
        }
    }
}
