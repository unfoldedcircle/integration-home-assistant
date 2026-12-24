// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Tests the connection to Home Assistant.

use std::process::ExitCode;

use clap::Parser;
use ha_tools::{Connection, Failure, Session};
use tracing::info;

/// Home Assistant server communication test
#[derive(Parser)]
#[command(name = "ha-test", version = intg_hass::APP_VERSION, author = "Unfolded Circle ApS")]
struct Options {
    #[command(flatten)]
    connection: Connection,
}

fn main() -> ExitCode {
    ha_tools::run(test(Options::parse()))
}

async fn test(options: Options) -> Result<(), Failure> {
    let mut session = Session::start(options.connection).await?;
    let entities = session.entities().await?;
    let count = entities.len();
    let list = serde_json::Value::Array(entities);
    info!("available entities:\n{list}");
    session.end().await?;
    info!("the connection works: {count} entities");
    Ok(())
}
