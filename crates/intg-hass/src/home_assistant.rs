// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The connection to Home Assistant, as a hub of the SDK (ADR 0006).
//!
//! The [`Supervisor`] of the SDK decides when to connect: while a Remote is awake, and again after a
//! delay when it failed. Here is what one connection does, and what is kept from one to the next.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ha_client::{AccessToken, Config, EndReason, Event, HaClient, Heartbeat};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::{error, info};
use ucr_integration::hub::{HubHandle, RefreshError, RefreshRequest};
use ucr_integration::supervisor::{ConnectError, Link, RetryPolicy, Supervisor};
use ucr_integration::{Error, IntegrationHandle, Remotes, Wanted};

use crate::APP_VERSION;
use crate::catalog::{Catalog, RemoteView};
use crate::display::Display;
use crate::entities::Commands;
use crate::settings::{Access, Reconnect, Settings, SettingsStore};

/// The identifier of the hub, for the log.
const HUB: &str = "home-assistant";

/// How many requests of a Remote wait to be taken by the connection. The SDK makes one at a time.
const MAX_REFRESHES_WAITING: usize = 4;

/// How long a request of a Remote waits for the states: as long as the SDK waits. After that the
/// next request has to ask Home Assistant again.
const REFRESH_LIMIT: Duration = Duration::from_secs(5);

/// A Remote asks for the entities or their states, and waits until they are up to date.
type Refresh = (RefreshRequest, oneshot::Sender<()>);

/// What the environment says about a connection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConnectionOptions {
    /// `UC_DISABLE_CERT_VERIFICATION`: accept any certificate, whatever the settings say.
    accept_invalid_certs: bool,
    /// `UC_HASS_MSG_TRACING`: log the received messages.
    trace_incoming: bool,
    /// `UC_HASS_MSG_TRACING`: log the sent messages.
    trace_outgoing: bool,
}

impl ConnectionOptions {
    /// Reads the variables through `var`.
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Self {
        let tracing = var("UC_HASS_MSG_TRACING").unwrap_or_default();
        let unchecked = var("UC_DISABLE_CERT_VERIFICATION").unwrap_or_default();
        Self {
            accept_invalid_certs: matches!(unchecked.as_str(), "true" | "1"),
            trace_incoming: matches!(tracing.as_str(), "in" | "all"),
            trace_outgoing: matches!(tracing.as_str(), "out" | "all"),
        }
    }
}

/// Home Assistant, connected while a Remote is awake. Cheap to clone. Dropping it changes nothing.
#[derive(Debug, Clone)]
pub struct HomeAssistant {
    hub: HubHandle,
    client: watch::Receiver<Option<HaClient>>,
}

impl HomeAssistant {
    /// Adds the hub to the driver, and connects from now on while a Remote is awake.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] if the driver is not running any more
    pub async fn start(
        driver: &IntegrationHandle,
        store: SettingsStore,
        settings: Settings,
        options: ConnectionOptions,
    ) -> Result<Self, Error> {
        let hub = driver.add_hub(HUB).await?;
        let (current, client) = watch::channel(None);
        let policy = retry_policy(&settings.connection.reconnect);
        let (refresh, refreshes) = watch::channel(None);
        hub.set_refresh(move |what| ask(refreshes.clone(), what))
            .await?;
        let connector = Arc::new(Connector {
            store,
            settings,
            options,
            series: Mutex::default(),
            hub: hub.clone(),
            commands: Commands::new(client.clone()),
            remotes: driver.remotes(),
            remote: Mutex::default(),
            current,
            refresh,
        });
        Supervisor::new(hub.device())
            .policy(policy)
            .run(move |link| connector.clone().attempt(link));
        Ok(Self { hub, client })
    }

    /// The hub, which all entities belong to.
    #[must_use]
    pub fn hub(&self) -> &HubHandle {
        &self.hub
    }

    /// The client of the connection, if there is one that can be used.
    #[must_use]
    pub fn client(&self) -> Option<HaClient> {
        self.client.borrow().clone()
    }
}

/// Asks the connection to bring the entities up to date, and waits until they are.
async fn ask(
    connection: watch::Receiver<Option<mpsc::Sender<Refresh>>>,
    what: RefreshRequest,
) -> Result<(), RefreshError> {
    let connection = connection.borrow().clone();
    let ended = || RefreshError::new("the connection to Home Assistant has ended");
    let (done, answer) = oneshot::channel();
    let connection = connection.ok_or_else(ended)?;
    connection.send((what, done)).await.map_err(|_| ended())?;
    let answer = tokio::time::timeout(REFRESH_LIMIT, answer).await;
    let late = |_| RefreshError::new("Home Assistant has not sent the states");
    answer.map_err(late)?.map_err(|_| ended())
}

/// When the SDK tries again. The shortening at random and the time after which a connection counts
/// as stable are those of the SDK, which are the ones of the released driver.
fn retry_policy(reconnect: &Reconnect) -> RetryPolicy {
    RetryPolicy::default()
        .with_backoff(
            Duration::from_millis(reconnect.duration_ms),
            Duration::from_millis(reconnect.duration_max_ms),
        )
        .with_factor(reconnect.backoff_factor.into())
}

/// The attempts to connect that belong together: from the moment a Remote needs the connection until
/// no Remote does, or Home Assistant rejects the token.
struct Series {
    /// Taken once, so that a new address or token has its effect with the next series.
    access: Access,
    /// The attempts since the start or the last usable connection.
    attempts: u32,
    since: Instant,
    /// Knows whether no Remote needed the connection for a moment since the series began. That can
    /// happen between two attempts, when nothing of the driver runs.
    wanted: Wanted,
    /// How the sensors are displayed, if it was read in this series.
    display: Display,
}

impl Series {
    async fn is_over(&mut self) -> bool {
        // Without a wait: whether it has happened already.
        let released = tokio::time::timeout(Duration::ZERO, self.wanted.released());
        released.await.is_ok()
    }
}

struct Connector {
    store: SettingsStore,
    settings: Settings,
    options: ConnectionOptions,
    /// The series that goes on with the next attempt. None while an attempt runs, so that a series
    /// ends with an attempt the SDK gives up.
    series: Mutex<Option<Series>>,
    hub: HubHandle,
    commands: Commands,
    remotes: Remotes,
    /// What was last known of the Remote.
    remote: Mutex<RemoteView>,
    current: watch::Sender<Option<HaClient>>,
    /// The way of a refresh to the connection.
    refresh: watch::Sender<Option<mpsc::Sender<Refresh>>>,
}

impl Connector {
    /// The connect function of the supervisor.
    async fn attempt(self: Arc<Self>, link: Link) -> Result<(), ConnectError> {
        let mut kept = self.series().take();
        if let Some(series) = &mut kept
            && series.is_over().await
        {
            kept = None;
        }
        let mut series = kept.unwrap_or_else(|| Series {
            wanted: link.device().wanted(),
            access: self.store.access(&self.settings),
            attempts: 0,
            since: Instant::now(),
            display: Display::default(),
        });
        let result = self.connection(&link, &mut series).await;
        if let Err(ConnectError::Unreachable(_)) = result {
            *self.series() = Some(series);
        }
        result
    }

    /// One connection, from the attempt to its end.
    async fn connection(&self, link: &Link, series: &mut Series) -> Result<(), ConnectError> {
        let Series {
            access,
            attempts,
            since,
            display,
            ..
        } = series;
        if !access.is_complete() {
            let missing = "a setup is needed: the address or the access token is missing";
            // Not tried again by itself, but when a Remote asks.
            return Err(ConnectError::Unauthorized(missing.to_owned()));
        }
        *attempts = attempts.saturating_add(1);
        self.commands.set_server(&access.url);
        let mut remotes = self.remotes.clone();
        let remote = self.remote(&remotes);
        let config = config(access, &self.settings, self.options, &remote);
        let (client, mut events) = ha_client::connect(config).map_err(|error| {
            error!(%error, "cannot connect to Home Assistant with these settings");
            ConnectError::Unreachable(error.to_string())
        })?;
        let mut catalog = Catalog::new(
            self.hub.clone(),
            self.commands.clone(),
            client.clone(),
            remote.clone(),
            display,
        );
        let (refresh, mut refreshes) = mpsc::channel(MAX_REFRESHES_WAITING);
        let current = Current(self);
        let mut usable = false;
        loop {
            let event = tokio::select! {
                () = link.released() => {
                    drop(current);
                    client.close();
                    // The SDK limits the time for it.
                    client.closed().await;
                    return Ok(());
                }
                event = events.recv() => event,
                changed = remotes.changed() => {
                    changed.map_err(|error| ConnectError::Unreachable(error.to_string()))?;
                    catalog.remote_changed(self.remote(&remotes)).await?;
                    continue;
                }
                Some((what, done)) = refreshes.recv() => {
                    // A change of the Remotes before this request can still be waiting above.
                    catalog.remote_changed(self.remote(&remotes)).await?;
                    catalog.refresh(what, done);
                    continue;
                }
                step = catalog.step() => {
                    catalog.go_on(step).await?;
                    continue;
                }
            };
            match event {
                Some(Event::Ready { component }) => {
                    info!(attempts, after = ?since.elapsed(), "connected to Home Assistant");
                    usable = true;
                    current.set(client.clone(), refresh.clone());
                    link.connected().await;
                    catalog.start(component);
                }
                Some(Event::Ended(EndReason::Unauthorized)) => {
                    return Err(ConnectError::Unauthorized(
                        EndReason::Unauthorized.to_string(),
                    ));
                }
                Some(Event::Ended(reason)) if usable => {
                    *attempts = 0;
                    *since = Instant::now();
                    return Err(ConnectError::Unreachable(reason.to_string()));
                }
                Some(Event::Ended(reason)) => {
                    let since = since.elapsed();
                    let reason = format!("{reason} (attempt {attempts}, after {since:?})");
                    return Err(ConnectError::Unreachable(reason));
                }
                Some(Event::ComponentFound) => catalog.start(true),
                Some(Event::States { key, states }) => catalog.states(key, states).await?,
                Some(Event::StateChanged { entity, time_fired }) => {
                    if let Some(fired) = time_fired {
                        self.commands.learn_clock(fired);
                    }
                    catalog.changed(entity).await?;
                }
                Some(Event::Removed { entity_id }) => catalog.removed(&entity_id).await?,
                Some(Event::ComponentEntities(states)) => catalog.chosen(&states).await?,
                // A replaced request for states is one the catalog has replaced itself.
                Some(
                    Event::Authenticated { .. }
                    | Event::StatesReplaced { .. }
                    | Event::Subscription { .. },
                ) => {}
                None => return Err(ConnectError::Unreachable("the client is gone".to_owned())),
            }
        }
    }

    /// What is known of the Remote now.
    fn remote(&self, remotes: &Remotes) -> RemoteView {
        let mut remote = self.remote.lock().unwrap_or_else(PoisonError::into_inner);
        remote.update(&remotes.get());
        remote.clone()
    }

    fn series(&self) -> MutexGuard<'_, Option<Series>> {
        self.series.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The connection that commands and requests of a Remote go to. There is none as soon as this is
/// dropped, also when the SDK ends the connect function.
struct Current<'a>(&'a Connector);

impl Current<'_> {
    fn set(&self, client: HaClient, refresh: mpsc::Sender<Refresh>) {
        self.0.current.send_replace(Some(client));
        self.0.refresh.send_replace(Some(refresh));
    }
}

impl Drop for Current<'_> {
    fn drop(&mut self) {
        self.0.current.send_replace(None);
        self.0.refresh.send_replace(None);
    }
}

fn config(
    access: &Access,
    settings: &Settings,
    options: ConnectionOptions,
    remote: &RemoteView,
) -> Config {
    let connection = &settings.connection;
    let limit = connection
        .request_timeout
        .max(connection.connection_timeout);
    let heartbeat = &connection.heartbeat;
    Config {
        url: access.url.to_string(),
        token: AccessToken::new(access.token.clone()),
        connect_timeout: Duration::from_secs(limit.into()),
        max_message_size: usize::try_from(connection.max_frame_size_kb)
            .unwrap_or(usize::MAX)
            .saturating_mul(1024),
        accept_invalid_certs: connection.disable_cert_validation || options.accept_invalid_certs,
        heartbeat: Heartbeat::new(
            Duration::from_secs(heartbeat.interval_sec),
            Duration::from_secs(heartbeat.timeout_sec),
            heartbeat.ping_frames,
        ),
        remote_name: remote.name.clone(),
        subscribed_entities: remote.used.clone(),
        driver_version: APP_VERSION.to_owned(),
        trace_incoming: options.trace_incoming,
        trace_outgoing: options.trace_outgoing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{ConnectionSettings, parse_address};

    fn settings(connection: ConnectionSettings) -> (Access, Settings) {
        let url = parse_address("https://ha.example.com/api/websocket").expect("an address");
        let access = Access {
            url: url.clone(),
            token: "secret".to_owned(),
        };
        let settings = Settings {
            url,
            token: String::new(),
            connection,
        };
        (access, settings)
    }

    fn options(tracing: &str, unchecked: &str) -> ConnectionOptions {
        ConnectionOptions::read(|name| match name {
            "UC_HASS_MSG_TRACING" => Some(tracing.to_owned()),
            "UC_DISABLE_CERT_VERIFICATION" => Some(unchecked.to_owned()),
            _ => None,
        })
    }

    #[test]
    fn the_retry_policy_has_the_settings_and_the_numbers_of_the_released_driver() {
        let policy = retry_policy(&Reconnect::default());
        let delays = [1, 2, 3, 20].map(|failed| policy.delay(failed, 0.0).as_millis());
        assert_eq!(delays, [1000, 1500, 2250, 30_000]);
        // Of the SDK: a change there would be one here.
        assert!((policy.jitter() - 0.2).abs() < f64::EPSILON);
        assert_eq!(policy.stable_after(), Duration::from_secs(30));
    }

    #[test]
    fn a_maximum_below_the_first_delay_counts_as_the_first_delay() {
        let policy = retry_policy(&Reconnect {
            duration_ms: 3000,
            duration_max_ms: 2000,
            ..Reconnect::default()
        });
        assert_eq!(policy.delay(1, 0.0), Duration::from_secs(3));
        assert_eq!(policy.delay(9, 0.0), Duration::from_secs(3));
    }

    #[test]
    fn a_connection_gets_the_settings() {
        let (access, settings) = settings(ConnectionSettings {
            connection_timeout: 15,
            max_frame_size_kb: 2,
            ..ConnectionSettings::default()
        });
        let config = config(
            &access,
            &settings,
            ConnectionOptions::default(),
            &RemoteView::default(),
        );
        assert_eq!(config.url, "wss://ha.example.com/api/websocket");
        assert_eq!(config.token, AccessToken::new("secret"));
        assert_eq!(config.connect_timeout, Duration::from_secs(15));
        assert_eq!(config.max_message_size, 2048);
        assert!(!config.accept_invalid_certs);
        assert_eq!(config.driver_version, APP_VERSION);
    }

    #[test]
    fn the_longer_timeout_counts_and_a_huge_frame_size_does_not_overflow() {
        let (access, settings) = settings(ConnectionSettings {
            request_timeout: 20,
            max_frame_size_kb: u64::MAX,
            ..ConnectionSettings::default()
        });
        let config = config(
            &access,
            &settings,
            ConnectionOptions::default(),
            &RemoteView::default(),
        );
        assert_eq!(config.connect_timeout, Duration::from_secs(20));
        assert_eq!(config.max_message_size, usize::MAX);
    }

    #[test]
    fn the_certificate_check_is_off_with_the_setting_or_the_variable() {
        let unchecked = |setting, variable| {
            let (access, settings) = settings(ConnectionSettings {
                disable_cert_validation: setting,
                ..ConnectionSettings::default()
            });
            config(
                &access,
                &settings,
                options("", variable),
                &RemoteView::default(),
            )
            .accept_invalid_certs
        };
        assert!(!unchecked(false, "false"));
        assert!(!unchecked(false, "yes"));
        assert!(unchecked(true, "false"));
        assert!(unchecked(false, "true"));
        assert!(unchecked(false, "1"));
    }

    #[test]
    fn libraries_write_no_trace_records() {
        // One of them would show the access token.
        assert_eq!(log::STATIC_MAX_LEVEL, log::LevelFilter::Debug);
    }

    #[test]
    fn the_variable_for_the_tracing_names_the_direction() {
        let traced = |value| {
            let options = options(value, "");
            (options.trace_incoming, options.trace_outgoing)
        };
        assert_eq!(traced("in"), (true, false));
        assert_eq!(traced("out"), (false, true));
        assert_eq!(traced("all"), (true, true));
        assert_eq!(traced("true"), (false, false));
        assert_eq!(
            ConnectionOptions::read(|_| None),
            ConnectionOptions::default()
        );
    }
}
