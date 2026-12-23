// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The program itself, as the Remote starts it.

use std::process::Command;

#[test]
fn the_driver_does_not_start_with_an_address_it_cannot_use() {
    let output = Command::new(env!("CARGO_BIN_EXE_intg-hass"))
        .env("UC_HASS_URL", "ha.example.com")
        .env("UC_DISABLE_MDNS_PUBLISH", "true")
        .env("UC_INTEGRATION_INTERFACE", "127.0.0.1")
        .env("UC_INTEGRATION_HTTP_PORT", "0")
        .env("RUST_LOG", "info")
        .output()
        .expect("the driver runs");
    assert_eq!(output.status.code(), Some(1));
    let log = [output.stdout, output.stderr].concat();
    let log = String::from_utf8_lossy(&log);
    assert!(log.contains("UC_HASS_URL cannot be used"), "{log}");
}
