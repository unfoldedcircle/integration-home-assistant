// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Whether the driver can connect to Home Assistant with the entered settings.
//!
//! It is a connection of its own, which only logs in. The one in use goes on meanwhile.

use std::time::Duration;

use ha_client::{Config, ConnectError, EndReason, Event, Loss};
use tracing::{error, info};

/// How long the check may take in all.
const LIMIT: Duration = Duration::from_secs(15);
/// How long the connection may take to close afterwards.
const CLOSE_LIMIT: Duration = Duration::from_millis(500);

/// Why it did not work, as far as a user can do something about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failure {
    /// Home Assistant does not accept the token.
    Rejected,
    /// Nothing came in time.
    NoAnswer,
    /// The host is not known, or refuses the connection.
    Unreachable,
    /// The certificate is not trusted, or the server does not use TLS.
    Tls,
    /// Something else than Home Assistant answers.
    NoApi,
    /// Anything else. The log has more.
    Other,
}

impl Failure {
    /// The key of its text. All but the first name the address.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Rejected => "error.token_rejected",
            Self::NoAnswer => "error.no_answer",
            Self::Unreachable => "error.unreachable",
            Self::Tls => "error.tls",
            Self::NoApi => "error.no_api",
            Self::Other => "error.failed",
        }
    }
}

impl From<&EndReason> for Failure {
    fn from(reason: &EndReason) -> Self {
        match reason {
            EndReason::Unauthorized => Self::Rejected,
            EndReason::Unreachable(ConnectError::Timeout) | EndReason::HeartbeatTimeout => {
                Self::NoAnswer
            }
            EndReason::Unreachable(ConnectError::Io { .. }) => Self::Unreachable,
            EndReason::Unreachable(ConnectError::Tls(_)) => Self::Tls,
            // Another server closes the connection, or sends something else.
            EndReason::Unreachable(ConnectError::Http(_) | ConnectError::Other(_))
            | EndReason::Protocol(_)
            | EndReason::Lost(Loss::ByServer { .. }) => Self::NoApi,
            EndReason::Lost(_) | EndReason::Closed => Self::Other,
        }
    }
}

/// Logs in to Home Assistant and closes the connection.
///
/// # Errors
///
/// [`Failure`]
pub(super) async fn check(config: Config) -> Result<(), Failure> {
    let (client, mut events) = ha_client::connect(config).map_err(|error| {
        error!(%error, "cannot connect to Home Assistant with the entered settings");
        Failure::Other
    })?;
    let accepted = async {
        loop {
            match events.recv().await {
                Some(Event::Authenticated { .. }) => return Ok(()),
                Some(Event::Ended(reason)) => {
                    info!(%reason, "the check of the entered settings has failed");
                    return Err(Failure::from(&reason));
                }
                Some(_) => {}
                None => return Err(Failure::Other),
            }
        }
    };
    let result = tokio::time::timeout(LIMIT, accepted).await;
    client.close();
    let _ = tokio::time::timeout(CLOSE_LIMIT, client.closed()).await;
    result.unwrap_or_else(|_| {
        info!("the check of the entered settings got no answer");
        Err(Failure::NoAnswer)
    })
}
