// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What the driver answers to a Remote, over a real connection.

use std::net::Ipv4Addr;

use intg_hass::{APP_VERSION, metadata};
use serde_json::{Value, json};
use ucr_integration::{INTEGRATION_API_VERSION, Integration};
use ucr_integration_testing::TestRemote;

/// Starts the driver on a free port and connects a Remote.
async fn connected() -> TestRemote {
    let integration = Integration::builder(metadata().expect("valid metadata"))
        .listen((Ipv4Addr::LOCALHOST, 0))
        .mdns(false)
        .bind()
        .await
        .expect("the driver binds");
    let address = integration.local_addr();
    tokio::spawn(integration.run());
    TestRemote::connect(address)
        .await
        .expect("the Remote connects")
}

async fn answer(msg: &str) -> Value {
    let response = connected()
        .await
        .request(msg, None)
        .await
        .expect("an answer");
    assert_eq!(response["code"], 200, "{response}");
    response["msg_data"].clone()
}

#[tokio::test]
async fn the_version_names_the_build_and_the_integration_api() {
    let version = answer("get_driver_version").await;

    assert_eq!(version["name"], "Home Assistant");
    assert_eq!(version["version"]["driver"], APP_VERSION);
    assert_eq!(version["version"]["api"], INTEGRATION_API_VERSION);
}

#[tokio::test]
async fn the_metadata_is_the_driver_json_with_the_version() {
    let metadata = answer("get_driver_metadata").await;

    let mut file: Value =
        serde_json::from_str(include_str!("../../../driver.json")).expect("valid JSON");
    file["version"] = json!(APP_VERSION);
    // Where the driver listens; not a part of the answer.
    file.as_object_mut().expect("an object").remove("port");
    assert_eq!(metadata, file);
}

#[tokio::test]
async fn there_are_no_entities_yet() {
    let entities = answer("get_available_entities").await;

    assert_eq!(entities["available_entities"], json!([]));
}
