// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The settings for the connection to Home Assistant.
//!
//! A setting has the value of the last source that holds it: the default, the file a setup has
//! stored, the environment. The address and the access token can also be provided by the Remote,
//! in two files, which come before all of these: see [`SettingsStore::access`].

pub mod limits;
mod stored;

use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};
use ucr_integration::config::{ConfigError, ConfigStore};
use url::Url;

use limits::{
    CONNECTION_TIMEOUT, HEARTBEAT_INTERVAL, HEARTBEAT_TIMEOUT, MAX_FRAME_SIZE_KB, RECONNECT_FACTOR,
    RECONNECT_FIRST_MS, RECONNECT_LONGEST_MS, REQUEST_TIMEOUT,
};
use stored::{Hass, StoredFile, lenient};

/// The address without any other source.
const DEFAULT_URL: &str = "ws://homeassistant.local:8123/api/websocket";

const DEFAULT_FILE_NAME: &str = "home-assistant.json";

/// The file of the Remote with the access token. The one with the address has `-URL` after it.
const TOKEN_FILE: &str = "ws-ha-api";

/// The default number of reconnect attempts of the versions 0.2.0 to 0.5.0. A setup stores every
/// setting, so an installation of that time has this limit although nobody chose it.
const OLD_DEFAULT_ATTEMPTS: u32 = 100;

/// The settings in effect, without what the Remote provides.
#[derive(Clone, PartialEq)]
pub struct Settings {
    /// The address of the WebSocket API of Home Assistant, with the scheme `ws` or `wss`.
    pub url: Url,
    /// The access token. Empty if there is none.
    pub token: String,
    /// Everything else.
    pub connection: ConnectionSettings,
}

/// The settings of the connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionSettings {
    /// In seconds. A connection attempt may take the larger one of this and `request_timeout`.
    #[serde(deserialize_with = "lenient::integer")]
    pub connection_timeout: u8,
    /// In seconds.
    #[serde(deserialize_with = "lenient::integer")]
    pub request_timeout: u8,
    /// The largest message of Home Assistant, in units of 1024 bytes. The setup of the released
    /// driver takes any number.
    #[serde(deserialize_with = "lenient::integer")]
    pub max_frame_size_kb: u64,
    /// The delays of the reconnection.
    pub reconnect: Reconnect,
    /// The heartbeat.
    pub heartbeat: Heartbeat,
    /// Without effect: kept for the released driver.
    #[serde(deserialize_with = "lenient::boolean")]
    pub disconnect_in_standby: bool,
    /// Whether to accept any certificate of Home Assistant.
    #[serde(deserialize_with = "lenient::boolean")]
    pub disable_cert_validation: bool,
}

/// When to connect again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reconnect {
    /// The number of attempts, or 0 for no limit.
    #[serde(deserialize_with = "lenient::integer")]
    pub attempts: u32,
    /// The first delay in milliseconds.
    #[serde(deserialize_with = "lenient::integer")]
    pub duration_ms: u64,
    /// The longest delay in milliseconds.
    #[serde(deserialize_with = "lenient::integer")]
    pub duration_max_ms: u64,
    /// By how much a delay is longer than the one before.
    #[serde(deserialize_with = "lenient::float")]
    pub backoff_factor: f32,
}

/// How a connection is watched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heartbeat {
    /// With WebSocket ping frames instead of messages of Home Assistant.
    #[serde(deserialize_with = "lenient::boolean")]
    pub ping_frames: bool,
    /// The time between two heartbeats in seconds. 0 turns the heartbeat off.
    #[serde(deserialize_with = "lenient::integer")]
    pub interval_sec: u64,
    /// How long Home Assistant may be silent, in seconds.
    #[serde(deserialize_with = "lenient::integer")]
    pub timeout_sec: u64,
}

impl Default for ConnectionSettings {
    fn default() -> Self {
        Self {
            connection_timeout: 6,
            request_timeout: 6,
            max_frame_size_kb: 5120,
            reconnect: Reconnect::default(),
            heartbeat: Heartbeat::default(),
            disconnect_in_standby: true,
            disable_cert_validation: false,
        }
    }
}

impl Default for Reconnect {
    fn default() -> Self {
        Self {
            attempts: 0,
            duration_ms: 1000,
            duration_max_ms: 30_000,
            backoff_factor: 1.5,
        }
    }
}

impl Default for Heartbeat {
    fn default() -> Self {
        Self {
            ping_frames: false,
            interval_sec: 20,
            timeout_sec: 40,
        }
    }
}

/// Takes the highest value a user can enter instead of a higher one.
fn cap<T: PartialOrd + Copy + fmt::Display>(name: &str, value: &mut T, limit: T) {
    if *value > limit {
        warn!(%value, %limit, "the stored setting {name} is too high: the limit is used");
        *value = limit;
    }
}

impl ConnectionSettings {
    /// Caps what is too high, and replaces what a connection cannot work with by the defaults.
    fn checked(mut self) -> Self {
        let (timeout, limit) = (&mut self.connection_timeout, *CONNECTION_TIMEOUT.end());
        cap("connection_timeout", timeout, limit);
        let (timeout, limit) = (&mut self.request_timeout, *REQUEST_TIMEOUT.end());
        cap("request_timeout", timeout, limit);
        let (size, limit) = (&mut self.max_frame_size_kb, *MAX_FRAME_SIZE_KB.end());
        cap("max_frame_size_kb", size, limit);
        self.reconnect.cap();
        self.heartbeat.cap();
        let reconnect = &mut self.reconnect;
        let grows = reconnect.backoff_factor.is_finite() && reconnect.backoff_factor >= 1.0;
        if !grows || reconnect.duration_ms < 100 || reconnect.duration_max_ms < 1000 {
            warn!("the reconnect settings are not valid: the defaults are used");
            *reconnect = Reconnect::default();
        }
        if reconnect.attempts == OLD_DEFAULT_ATTEMPTS {
            info!("100 reconnect attempts are the default of an old version: no limit is used");
            reconnect.attempts = 0;
        }
        let heartbeat = &mut self.heartbeat;
        let too_short = heartbeat.interval_sec < *HEARTBEAT_INTERVAL.start()
            || heartbeat.timeout_sec <= heartbeat.interval_sec;
        if heartbeat.interval_sec != 0 && too_short {
            warn!("the heartbeat settings are not valid: the defaults are used");
            *heartbeat = Heartbeat::default();
        }
        self
    }
}

impl Reconnect {
    fn cap(&mut self) {
        let (first, limit) = (&mut self.duration_ms, *RECONNECT_FIRST_MS.end());
        cap("reconnect.duration_ms", first, limit);
        let (longest, limit) = (&mut self.duration_max_ms, *RECONNECT_LONGEST_MS.end());
        cap("reconnect.duration_max_ms", longest, limit);
        let (factor, limit) = (&mut self.backoff_factor, *RECONNECT_FACTOR.end());
        // Infinity is no factor, and no high one.
        if factor.is_finite() {
            cap("reconnect.backoff_factor", factor, limit);
        }
    }
}

impl Heartbeat {
    fn cap(&mut self) {
        let (interval, limit) = (&mut self.interval_sec, *HEARTBEAT_INTERVAL.end());
        cap("heartbeat.interval_sec", interval, limit);
        let (timeout, limit) = (&mut self.timeout_sec, *HEARTBEAT_TIMEOUT.end());
        cap("heartbeat.timeout_sec", timeout, limit);
    }
}

impl fmt::Debug for Settings {
    /// Without the address, which can hold a password, and without the token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("connection", &self.connection)
            .finish_non_exhaustive()
    }
}

/// Where and with which token to connect.
#[derive(Clone, PartialEq, Eq)]
pub struct Access {
    /// The address.
    pub url: Url,
    /// The access token. Empty if there is none.
    pub token: String,
}

impl Access {
    /// Whether the driver can connect with it. Otherwise it needs a setup.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.url.has_host() && !self.token.is_empty()
    }
}

/// An address that the driver cannot use.
#[derive(Debug, PartialEq, Eq)]
pub enum AddressError {
    /// It is no URL.
    NoUrl(url::ParseError),
    /// It is a URL for something else than Home Assistant.
    Scheme(String),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoUrl(error) => write!(f, "no valid URL: {error}"),
            Self::Scheme(scheme) => {
                write!(f, "the scheme {scheme} is none of ws, wss, http and https")
            }
        }
    }
}

impl std::error::Error for AddressError {}

/// Reads an address of Home Assistant. One with an HTTP scheme gets the WebSocket scheme.
///
/// # Errors
///
/// [`AddressError`]
pub fn parse_address(address: &str) -> Result<Url, AddressError> {
    let url = to_websocket(Url::parse(address).map_err(AddressError::NoUrl)?);
    match url.scheme() {
        "ws" | "wss" => Ok(url),
        other => Err(AddressError::Scheme(other.to_owned())),
    }
}

fn to_websocket(mut url: Url) -> Url {
    let scheme = match url.scheme() {
        "http" => "ws",
        "https" => "wss",
        _ => return url,
    };
    // Between these schemes it cannot fail.
    let _ = url.set_scheme(scheme);
    url
}

/// What the environment variables say about the settings.
#[derive(Clone, Default)]
pub struct Environment {
    /// `UC_HASS_URL`
    url: Option<String>,
    /// `UC_HASS_TOKEN`
    token: Option<String>,
    /// `UC_TOKENS_HOME`: the directory with the connection data of the Remote.
    tokens_home: Option<PathBuf>,
}

impl Environment {
    /// Reads the variables through `var`. An empty variable is a value.
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            url: var("UC_HASS_URL"),
            token: var("UC_HASS_TOKEN"),
            tokens_home: var("UC_TOKENS_HOME").map(PathBuf::from),
        }
    }
}

/// Loads and stores the settings.
#[derive(Clone)]
pub struct SettingsStore {
    file: ConfigStore<StoredFile>,
    environment: Environment,
}

impl SettingsStore {
    /// The settings of this process: the file `UC_USER_CFG_FILENAME` in the directory
    /// `UC_CONFIG_HOME`, and the variables of the process.
    #[must_use]
    pub fn of_process() -> Self {
        let var = |name: &str| std::env::var(name).ok();
        let name = var("UC_USER_CFG_FILENAME").unwrap_or_else(|| DEFAULT_FILE_NAME.to_owned());
        let file = ucr_integration::config::config_dir().join(name);
        Self::new(file, Environment::read(var))
    }

    /// The settings in this file, with this environment.
    pub fn new(file: impl Into<PathBuf>, environment: Environment) -> Self {
        Self {
            file: ConfigStore::at(file),
            environment,
        }
    }

    /// The stored file.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// Loads the settings in effect. A stored file that cannot be used is left as it is, and counts
    /// as none.
    ///
    /// # Errors
    ///
    /// [`AddressError`] if the address in `UC_HASS_URL` cannot be used
    pub fn load(&self) -> Result<Settings, AddressError> {
        // Otherwise only a missing setup is reported, and one does not help: after the next start
        // the empty variable comes before the token it stored.
        if self.environment.token.as_deref() == Some("") {
            error!("UC_HASS_TOKEN is set but empty: a stored access token is not used");
        }
        // Read here and not by the store of the SDK, which does not take every form of the file.
        let stored = match std::fs::read(self.path()) {
            Ok(content) => stored::parse(&content).unwrap_or_else(|error| {
                error!(%error, "the stored settings cannot be used");
                Hass::default()
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                info!("there are no stored settings");
                Hass::default()
            }
            Err(error) => {
                error!(%error, "the stored settings cannot be read");
                Hass::default()
            }
        };
        match self.settings(stored) {
            // Then it is the stored address: without it, the rest of the file is of no use.
            Err(error) if self.environment.url.is_none() => {
                error!(%error, "the stored settings cannot be used: the address is not valid");
                self.settings(Hass::default())
            }
            settings => settings,
        }
    }

    /// Puts the environment over the stored settings.
    fn settings(&self, stored: Hass) -> Result<Settings, AddressError> {
        let Environment { url, token, .. } = &self.environment;
        Ok(Settings {
            url: parse_address(url.as_deref().unwrap_or(&stored.url))?,
            token: token.clone().unwrap_or(stored.token),
            connection: stored.connection.checked(),
        })
    }

    /// Stores the settings: the file is replaced as a whole.
    ///
    /// # Errors
    ///
    /// [`ConfigError`] if the file cannot be written. It is as it was then.
    pub async fn store(&self, settings: &Settings) -> Result<(), ConfigError> {
        let hass = Hass {
            url: settings.url.to_string(),
            token: settings.token.trim().to_owned(),
            connection: settings.connection.clone(),
        };
        self.file.store(&StoredFile { hass }).await
    }

    /// The address and the token to connect with: what the Remote provides at this moment, each on
    /// its own, or else what the settings say. To be asked for each connection, since the Remote
    /// can change them at any time. They do not belong into the settings that are stored.
    ///
    /// It reads two small files.
    #[must_use]
    pub fn access(&self, settings: &Settings) -> Access {
        let url = self.provided(&format!("{TOKEN_FILE}-URL"));
        let url = url.and_then(|url| match Url::parse(&url) {
            Ok(url) => Some(to_websocket(url)),
            Err(error) => {
                error!(%error, "the address the Remote provides is no valid URL");
                None
            }
        });
        Access {
            url: url.unwrap_or_else(|| settings.url.clone()),
            token: self
                .provided(TOKEN_FILE)
                .unwrap_or_else(|| settings.token.clone()),
        }
    }

    /// Whether the Remote provides both the address and the token at this moment, so that there is
    /// nothing to ask a user for.
    #[must_use]
    pub fn is_provided(&self) -> bool {
        let address = self.provided(&format!("{TOKEN_FILE}-URL"));
        let address = address.and_then(|address| Url::parse(&address).ok());
        let token = self.provided(TOKEN_FILE);
        address.is_some_and(|address| address.has_host())
            && token.is_some_and(|token| !token.is_empty())
    }

    /// The content of a file of the Remote.
    fn provided(&self, name: &str) -> Option<String> {
        let file = self.environment.tokens_home.as_ref()?.join(name);
        if !file.is_file() {
            return None;
        }
        match std::fs::read_to_string(file) {
            Ok(content) => Some(content.trim().to_owned()),
            Err(error) => {
                error!(%error, name, "the file of the Remote cannot be read");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
