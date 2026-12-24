// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Home Assistant integration driver for the Unfolded Circle Remote Two and Remote 3, on the Rust
//! integration SDK.
//!
//! It is set up, and offers the entities of Home Assistant and its voice assistant. The driver that is released
//! is in `crates/legacy`, see `docs/sdk-migration/PLAN.md`.

pub mod args;
mod catalog;
mod clock;
mod display;
mod entities;
pub mod home_assistant;
pub mod settings;
mod setup;
mod texts;
mod voice;

use ucr_integration::{DriverMetadata, Error, Integration, IntegrationBuilder};

use home_assistant::{ConnectionOptions, HomeAssistant};
use settings::{Settings, SettingsStore};
use setup::Setup;
use texts::Texts;

/// The version of the build, from git: see `build.rs`.
pub const APP_VERSION: &str = env!("APP_VERSION");

const DRIVER_JSON: &str = include_str!("../../../driver.json");

/// The metadata of the driver: `driver.json` with the version of the build.
///
/// # Errors
///
/// [`Error::InvalidMetadata`] if `driver.json` is not valid.
pub fn metadata() -> Result<DriverMetadata, Error> {
    Ok(DriverMetadata::from_json(DRIVER_JSON)?.with_version(APP_VERSION))
}

/// Starts the driver with its setup and its connection to Home Assistant. It answers the Remotes when
/// the integration runs.
///
/// # Errors
///
/// If the driver cannot listen, or its texts are not valid
pub async fn start(
    builder: IntegrationBuilder,
    store: SettingsStore,
    settings: Settings,
    options: ConnectionOptions,
) -> Result<(Integration, HomeAssistant), Box<dyn std::error::Error + Send + Sync>> {
    let texts = Texts::new()?;
    let setup = Setup::new(texts.setup());
    let assistant = texts.assistant();
    let builder = builder
        .setup(setup.clone())
        .setup_timeout(setup::TIME_LIMIT);
    let integration = builder.bind().await?;
    let handle = integration.handle();
    let home_assistant = HomeAssistant::start(&handle, store, settings, options, assistant).await?;
    setup.set(home_assistant.clone());
    Ok((integration, home_assistant))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metadata_is_the_one_of_the_released_driver() {
        let metadata = metadata().expect("driver.json is valid");

        assert_eq!(metadata.driver_id(), "hass");
        assert_eq!(metadata.version(), APP_VERSION);
        assert_eq!(metadata.port(), Some(8000));
    }

    #[test]
    fn a_version_fits_into_the_metadata() {
        assert!(!APP_VERSION.is_empty());
        assert!(!APP_VERSION.starts_with('v'));
        assert!(APP_VERSION.len() <= 40, "{APP_VERSION}");
    }
}
