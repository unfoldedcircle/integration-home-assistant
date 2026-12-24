// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Starts the Home Assistant integration driver.

use std::error::Error;
use std::process::ExitCode;

use intg_hass::args::{self, Action};
use intg_hass::home_assistant::{ConnectionOptions, HomeAssistant};
use intg_hass::settings::SettingsStore;
use intg_hass::{APP_VERSION, metadata};
use tracing::{error, info, warn};
use ucr_integration::{Integration, ShutdownSignal};

fn main() -> ExitCode {
    // An argument that is not UTF-8 is shown with a replacement character, and is no reason to panic.
    let args = std::env::args_os().skip(1);
    match args::parse(args.map(|arg| arg.to_string_lossy().into_owned())) {
        Ok(Action::Run { ignored_config }) => start(&ignored_config),
        Ok(Action::Help) => {
            println!("{}", args::HELP);
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("uc-intg-hass {APP_VERSION}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("error: {problem}\n\nFor more information, try '--help'.");
            ExitCode::from(2)
        }
    }
}

#[tokio::main]
async fn start(ignored_config: &[String]) -> ExitCode {
    ucr_integration::logging::init();
    match run(ignored_config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "the driver cannot run");
            ExitCode::FAILURE
        }
    }
}

async fn run(ignored_config: &[String]) -> Result<(), Box<dyn Error>> {
    // Catches the stop signal from here on, also while the driver starts.
    let signal = ShutdownSignal::new();
    for file in ignored_config {
        warn!(
            file,
            "the option -c has no effect: the configuration file is not read"
        );
    }
    // One crypto provider for the whole process, before anything builds a TLS configuration.
    if rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_err()
    {
        warn!("a crypto provider was installed before the driver's");
    }

    let store = SettingsStore::of_process();
    let settings = store.load();
    let settings = settings.map_err(|error| format!("UC_HASS_URL cannot be used: {error}"))?;
    if !store.access(&settings).is_complete() {
        info!("a setup is needed: the address or the access token of Home Assistant is missing");
    }

    let metadata = metadata()?;
    let driver_id = metadata.driver_id().to_string();
    let integration = Integration::builder(metadata).bind().await?;
    let options = ConnectionOptions::read(|name| std::env::var(name).ok());
    HomeAssistant::start(&integration.handle(), store, settings, options).await?;
    info!(
        driver_id,
        version = APP_VERSION,
        address = %integration.local_addr(),
        "Home Assistant driver started"
    );
    Ok(integration.run_until(signal).await?)
}
