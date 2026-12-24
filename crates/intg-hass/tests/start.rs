// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The program itself, as the Remote starts it.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use fake_ha::FakeHa;
use serde_json::json;
use ucr_integration_testing::{SetupResult, TestRemote};

fn driver() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_intg-hass"));
    for name in [
        "UC_HASS_URL",
        "UC_HASS_TOKEN",
        "UC_TOKENS_HOME",
        "UC_USER_CFG_FILENAME",
        // Set for a CI job, too: the log has another format in the systemd journal.
        "JOURNAL_STREAM",
    ] {
        command.env_remove(name);
    }
    command
        .env("UC_DISABLE_MDNS_PUBLISH", "true")
        .env("UC_INTEGRATION_INTERFACE", "127.0.0.1")
        .env("RUST_LOG", "info");
    command
}

#[test]
fn the_driver_does_not_start_with_an_address_it_cannot_use() {
    let output = driver()
        .env("UC_HASS_URL", "ha.example.com")
        .env("UC_INTEGRATION_HTTP_PORT", "0")
        .output()
        .expect("the driver runs");
    assert_eq!(output.status.code(), Some(1));
    let log = [output.stdout, output.stderr].concat();
    let log = String::from_utf8_lossy(&log);
    assert!(log.contains("UC_HASS_URL cannot be used"), "{log}");
}

#[test]
fn an_empty_token_variable_is_an_error_in_the_log() {
    // With an address it cannot use, so that the program ends.
    let output = driver()
        .env("UC_HASS_TOKEN", "")
        .env("UC_HASS_URL", "ha.example.com")
        .env("UC_INTEGRATION_HTTP_PORT", "0")
        .output()
        .expect("the driver runs");
    let log = [output.stdout, output.stderr].concat();
    let log = String::from_utf8_lossy(&log);
    let line = log.lines().find(|line| line.contains("UC_HASS_TOKEN"));
    let line = line.unwrap_or_else(|| panic!("no line on the token: {log}"));
    assert!(line.contains("ERROR"), "{line}");
}

/// A running driver with its configuration directory. Both are gone at the end of the test.
struct Running {
    process: Child,
    home: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

/// Starts the program with this configuration directory, and connects a Remote.
async fn start(home: PathBuf, change: impl FnOnce(&mut Command)) -> (Running, TestRemote) {
    // A port that was free a moment ago: the log is the only other way to learn it.
    let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let address: SocketAddr = free.local_addr().expect("an address");
    drop(free);

    let mut command = driver();
    command
        .env("UC_CONFIG_HOME", &home)
        .env("UC_INTEGRATION_HTTP_PORT", address.port().to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    change(&mut command);
    let process = command.spawn().expect("the driver runs");
    let running = Running { process, home };
    let connect = async {
        loop {
            match TestRemote::connect(address).await {
                Ok(remote) => break remote,
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
    };
    let remote = tokio::time::timeout(Duration::from_secs(5), connect).await;
    (running, remote.expect("the driver serves Remotes"))
}

/// A configuration directory of a test.
fn directory(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("intg-hass-start-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&home).expect("a directory");
    home
}

/// Starts the program with this stored file, connects a Remote, and waits until Home Assistant has
/// accepted the stored token.
async fn connects_with(file: &str, name: Option<&str>) {
    let ha = FakeHa::start().await;
    let home = directory(file);
    let stored = json!({"hass": {"url": ha.url(), "token": "test-token"}});
    std::fs::write(home.join(file), stored.to_string()).expect("written");
    let (_running, _remote) = start(home, |command| {
        if let Some(name) = name {
            command.env("UC_USER_CFG_FILENAME", name);
        }
    })
    .await;
    ha.expect_client().await;
}

#[tokio::test]
async fn no_log_of_a_setup_has_a_token() {
    let ha = FakeHa::start().await;
    let home = directory("log");
    let log = home.join("log");
    let file = std::fs::File::create(&log).expect("a file");
    let errors = file.try_clone().expect("a file");
    let (running, mut remote) = start(home, |command| {
        command
            .env("RUST_LOG", "trace")
            .env("UC_API_MSG_TRACING", "all")
            .env("UC_HASS_MSG_TRACING", "all")
            .stdout(file)
            .stderr(errors);
    })
    .await;
    let setup = remote.start_setup(false, json!({"expert": "false"})).await;
    let mut setup = setup.expect("a setup");
    for token in ["wrong-token", "test-token"] {
        let page = setup.expect_page("Home Assistant settings").await;
        page.expect("the page");
        let answer = json!({"url": ha.url(), "token": token});
        setup.answer(answer).await.expect("accepted");
    }
    let result = setup.expect_result().await.expect("the end");
    assert_eq!(result, SetupResult::Completed);
    let log = std::fs::read_to_string(log).expect("a log");
    drop(running);
    assert!(log.contains("the settings of the setup are stored"));
    for token in ["wrong-token", "test-token"] {
        let line = log.lines().find(|line| line.contains(token));
        assert_eq!(line, None);
    }
}

#[tokio::test]
async fn the_driver_connects_with_the_settings_of_the_released_driver() {
    connects_with("home-assistant.json", None).await;
}

#[tokio::test]
async fn the_name_of_the_stored_file_can_be_given() {
    connects_with("other.json", Some("other.json")).await;
}
