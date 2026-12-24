// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the test tools have in common: they run the driver, with a simulated Remote connected to it.
//!
//! So a tool does exactly what the driver does on a Remote.

use std::error::Error;
use std::net::Ipv4Addr;
use std::process::ExitCode;
use std::time::Duration;

use clap::Args;
use intg_hass::home_assistant::{ConnectionOptions, HomeAssistant};
use intg_hass::settings::{SettingsStore, parse_address};
use serde_json::Value;
use tracing::{error, info};
use ucr_integration::logging::{self, Level};
use ucr_integration::{ErrorCode, Integration};
use ucr_integration_testing::TestRemote;

/// How long a tool may take in all.
const LIMIT: Duration = Duration::from_secs(30);
/// How long to wait before the driver is asked again for entities it does not have yet.
const PAUSE: Duration = Duration::from_millis(500);
/// How long the connection may take to close at the end.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

/// Why a tool could not do its work.
pub type Failure = Box<dyn Error + Send + Sync>;

/// The options of the connection to Home Assistant. They come before the settings in
/// home-assistant.json.
#[derive(Debug, Args)]
pub struct Connection {
    /// Home Assistant WebSocket API URL (overrides home-assistant.json)
    #[arg(short, long)]
    url: Option<String>,
    /// Disable SSL certificate verification (overrides home-assistant.json)
    #[arg(long)]
    disable_cert_validation: bool,
    /// Home Assistant long-lived access token (overrides home-assistant.json)
    #[arg(short, long)]
    token: Option<String>,
    /// TCP connection timeout in seconds (overrides home-assistant.json)
    #[arg(short, long)]
    connection_timeout: Option<u8>,
    /// Request timeout in seconds (overrides home-assistant.json)
    #[arg(short, long)]
    request_timeout: Option<u8>,
    /// Message tracing for HA server communication
    #[arg(long, visible_alias = "trace-level", value_name = "MESSAGES", default_value = "all",
        value_parser = ["in", "out", "all", "none"])]
    trace: String,
}

/// The driver with a simulated Remote, connected to Home Assistant.
pub struct Session {
    /// The simulated Remote.
    pub remote: TestRemote,
    home_assistant: HomeAssistant,
}

impl Session {
    /// Starts the driver with these options, and lets the Remote connect.
    ///
    /// # Errors
    ///
    /// [`Failure`] if an option cannot be used, or the driver does not start
    pub async fn start(options: Connection) -> Result<Self, Failure> {
        let store = SettingsStore::of_process();
        let mut settings = store.load()?;
        if let Some(url) = &options.url {
            settings.url = parse_address(url)?;
        }
        if let Some(token) = options.token {
            settings.token = token;
        }
        let connection = &mut settings.connection;
        connection.disable_cert_validation |= options.disable_cert_validation;
        if let Some(seconds) = options.connection_timeout {
            connection.connection_timeout = seconds;
        }
        if let Some(seconds) = options.request_timeout {
            connection.request_timeout = seconds;
        }
        if !store.access(&settings).is_complete() {
            return Err("the URL or the token of Home Assistant is missing".into());
        }

        let tracing = ConnectionOptions::read(|name| match name {
            "UC_HASS_MSG_TRACING" => Some(options.trace.clone()),
            _ => std::env::var(name).ok(),
        });
        let driver = Integration::builder(intg_hass::metadata()?)
            .listen((Ipv4Addr::LOCALHOST, 0))
            .mdns(false);
        let (driver, home_assistant) = intg_hass::start(driver, store, settings, tracing).await?;
        let address = driver.local_addr();
        tokio::spawn(driver.run());
        // It tells the driver nothing about itself: the Unfolded Circle component of Home Assistant
        // would take its name for that of a Remote.
        let remote = TestRemote::builder(address).manual_answers();
        let remote = remote.timeout(LIMIT);
        let mut remote = remote.connect().await?;
        remote.send_event("connect", None).await?;
        Ok(Self {
            remote,
            home_assistant,
        })
    }

    /// The entities of Home Assistant, as the Remote gets them. Waits for the connection.
    ///
    /// # Errors
    ///
    /// [`Failure`] if Home Assistant does not accept the token
    pub async fn entities(&mut self) -> Result<Vec<Value>, Failure> {
        loop {
            let request = self.remote.request("get_available_entities", None);
            let mut answer = request.await?["msg_data"].take();
            if let Value::Array(entities) = answer["available_entities"].take() {
                return Ok(entities);
            }
            let reason = answer["message"].as_str().unwrap_or("no reason given");
            if answer["code"] == ErrorCode::DeviceUnauthorized.as_str() {
                return Err(reason.into());
            }
            info!("no entities yet: {reason}");
            tokio::time::sleep(PAUSE).await;
        }
    }

    /// Disconnects from Home Assistant.
    ///
    /// # Errors
    ///
    /// [`Failure`] if the driver is gone
    pub async fn end(mut self) -> Result<(), Failure> {
        let client = self.home_assistant.client();
        self.remote.send_event("disconnect", None).await?;
        if let Some(client) = client {
            let _ = tokio::time::timeout(CLOSE_LIMIT, client.closed()).await;
        }
        Ok(())
    }
}

/// Runs the work of a tool with a log, and at most as long as a tool may take.
pub fn run(work: impl Future<Output = Result<(), Failure>>) -> ExitCode {
    logging::init_with_level(Level::Debug);
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let _ = provider.install_default();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            error!(%error, "cannot start");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        let late = |_| Err(format!("not done after {} seconds", LIMIT.as_secs()).into());
        tokio::time::timeout(LIMIT, work).await.unwrap_or_else(late)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "failed");
            ExitCode::FAILURE
        }
    }
}
