// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The settings of a connection, and what the transport gets of them.

use std::fmt;
use std::time::Duration;

use ucr_ws_client::WebSocketConfig;

use crate::{ConfigError, Heartbeat, UsedEntities};

/// Everything a connection needs. What outlives a connection is kept by the owner of the client,
/// and given to each new one.
#[derive(Clone)]
pub struct Config {
    /// The address of the WebSocket API, with the scheme `ws` or `wss`.
    pub url: String,
    /// The access token of a user of Home Assistant.
    pub token: AccessToken,
    /// The limit for a connection attempt: from the name resolution to the WebSocket handshake.
    pub connect_timeout: Duration,
    /// The largest message to accept, in bytes, in one frame or in several. A larger one ends the
    /// connection.
    pub max_message_size: usize,
    /// Whether to accept any certificate and host name, instead of what the system trusts.
    pub accept_invalid_certs: bool,
    /// How the connection is watched.
    pub heartbeat: Heartbeat,
    /// The name of the Remote, or an empty text while it is not known. See
    /// [`HaClient::set_remote_name`](crate::HaClient::set_remote_name).
    pub remote_name: String,
    /// The entities the Remotes use. See
    /// [`HaClient::set_subscribed_entities`](crate::HaClient::set_subscribed_entities).
    pub subscribed_entities: UsedEntities,
    /// The version of the driver, for the Unfolded Circle component of Home Assistant.
    pub driver_version: String,
    /// Whether to do nothing but log in, to find out whether the address and the token work. The
    /// connection is never [ready](crate::Event::Ready), and the Unfolded Circle component of Home
    /// Assistant does not hear of it: it would take it for the connection of the Remote.
    pub login_only: bool,
    /// Whether to log every received text message, at the level debug.
    pub trace_incoming: bool,
    /// Whether to log every sent message with its content, at the level debug: the text, but the
    /// type only if it holds the access token, and the size only if it is binary. Otherwise the
    /// log has the type of each.
    pub trace_outgoing: bool,
}

impl Config {
    /// The settings of the transport.
    pub(crate) fn transport(&self) -> Result<WebSocketConfig, ConfigError> {
        let mut settings = WebSocketConfig::builder()
            // A client is one connection, which is started when somebody listens.
            .connect_on_start(false)
            .max_reconnect_attempts(0u32)
            .connect_timeout(self.connect_timeout)
            // Home Assistant sends a message in one frame: the same limit for both.
            .max_frame_size(self.max_message_size)
            .max_message_size(self.max_message_size)
            .danger_accept_invalid_certs(self.accept_invalid_certs)
            // Its tracing would show the access token.
            .msg_tracing_in(false)
            .msg_tracing_out(false)
            .ping_enabled(false);
        if let Heartbeat::PingFrames { interval, .. } = self.heartbeat
            && let Some(missed) = self.heartbeat.missed_pongs()
        {
            settings = settings
                .ping_enabled(true)
                .ping_interval(interval)
                .max_missed_pongs(missed);
        }
        settings.build().map_err(|e| ConfigError(e.to_string()))
    }

    /// The address as a log may show it: without a user, a query and a fragment, which can hold
    /// a secret.
    pub(crate) fn address(&self) -> String {
        let end = self.url.find(['?', '#']).unwrap_or(self.url.len());
        let address = &self.url[..end];
        let Some((scheme, rest)) = address.split_once("://") else {
            // No address of a server. Whatever it is, it does not belong in a log.
            return "an invalid address".to_owned();
        };
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        format!("{scheme}://{host}{path}")
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("address", &self.address())
            .field("connect_timeout", &self.connect_timeout)
            .field("max_message_size", &self.max_message_size)
            .field("accept_invalid_certs", &self.accept_invalid_certs)
            .field("heartbeat", &self.heartbeat)
            .finish_non_exhaustive()
    }
}

/// An access token. It is never shown, neither with `Debug` nor in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    /// Takes the token as Home Assistant gave it to the user.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The token itself, for the message to Home Assistant.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken(…)")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The defaults of the driver, for an address nobody listens on.
    pub(crate) fn config() -> Config {
        Config {
            url: "ws://127.0.0.1:1/api/websocket".to_owned(),
            token: AccessToken::new("secret-token"),
            connect_timeout: Duration::from_secs(6),
            max_message_size: 5120 * 1024,
            accept_invalid_certs: false,
            heartbeat: Heartbeat::new(Duration::from_secs(20), Duration::from_secs(40), false),
            remote_name: "remote-kitchen".to_owned(),
            subscribed_entities: vec!["light.kitchen".to_owned()].into(),
            driver_version: "1.2.3".to_owned(),
            login_only: false,
            trace_incoming: false,
            trace_outgoing: false,
        }
    }

    /// The transport shows its settings only this way.
    fn transport(config: &Config) -> String {
        format!("{:?}", config.transport().expect("valid settings"))
    }

    fn assert_has(settings: &str, expected: &[&str]) {
        for setting in expected {
            assert!(settings.contains(setting), "no {setting} in {settings}");
        }
    }

    #[test]
    fn the_transport_makes_one_attempt_when_it_is_told_to() {
        let settings = transport(&config());
        let expected = ["connect_on_start: false", "max_reconnect_attempts: Some(0)"];
        assert_has(&settings, &expected);
    }

    #[test]
    fn the_limits_of_time_and_size_are_passed_on() {
        let settings = transport(&Config {
            connect_timeout: Duration::from_secs(15),
            max_message_size: 2048,
            ..config()
        });
        let expected = [
            "connect_timeout: 15s",
            "max_message_size: Some(2048)",
            "max_frame_size: Some(2048)",
        ];
        assert_has(&settings, &expected);
    }

    #[test]
    fn a_certificate_is_checked_unless_that_is_switched_off() {
        let checked = transport(&config());
        assert_has(&checked, &["danger_accept_invalid_certs: false"]);
        let unchecked = transport(&Config {
            accept_invalid_certs: true,
            ..config()
        });
        assert_has(&unchecked, &["danger_accept_invalid_certs: true"]);
    }

    #[test]
    fn ping_frames_are_sent_by_the_transport_and_ping_messages_are_not() {
        let with = |interval, ping_frames| {
            let (interval, timeout) = (Duration::from_secs(interval), Duration::from_secs(50));
            transport(&Config {
                heartbeat: Heartbeat::new(interval, timeout, ping_frames),
                ..config()
            })
        };
        let expected = [
            "ping_enabled: true",
            "ping_interval: 20s",
            "max_missed_pongs: 3",
        ];
        assert_has(&with(20, true), &expected);
        assert_has(&with(20, false), &["ping_enabled: false"]);
        assert_has(&with(0, true), &["ping_enabled: false"]);
    }

    #[test]
    fn the_rest_keeps_the_defaults_of_the_transport_and_its_tracing_is_off() {
        let settings = transport(&Config {
            trace_incoming: true,
            trace_outgoing: true,
            ..config()
        });
        let expected = [
            "msg_tracing_in: false",
            "msg_tracing_out: false",
            "max_send_queue: None",
            "write_timeout: None",
            "max_redirects: 5",
            "close_timeout: 5s",
            "tcp_nodelay: true",
        ];
        assert_has(&settings, &expected);
    }

    #[test]
    fn settings_the_transport_refuses_are_an_error() {
        for refused in [
            Config {
                connect_timeout: Duration::ZERO,
                ..config()
            },
            Config {
                max_message_size: 0,
                ..config()
            },
        ] {
            assert!(refused.transport().is_err(), "{refused:?}");
        }
    }

    #[test]
    fn the_address_for_the_log_has_no_secret() {
        for (url, expected) in [
            (
                "ws://ha.example.com:8123/api/websocket",
                "ws://ha.example.com:8123/api/websocket",
            ),
            (
                "wss://me:secret@ha.example.com/api?token=secret#secret",
                "wss://ha.example.com/api",
            ),
            ("wss://me:sec@ret@[::1]:8123", "wss://[::1]:8123"),
            ("ws://ha.example.com?x=a@b/c", "ws://ha.example.com"),
            ("secret", "an invalid address"),
        ] {
            let config = Config {
                url: url.to_owned(),
                ..config()
            };
            assert_eq!(config.address(), expected);
            assert!(!format!("{config:?}").contains("secret"));
        }
    }

    #[test]
    fn a_token_is_not_shown() {
        assert_eq!(format!("{:?}", config().token), "AccessToken(…)");
    }
}
