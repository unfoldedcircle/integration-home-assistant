// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

use super::*;

const ADDRESS: &str = "ws://ha.example.com:8123/api/websocket";

/// The files of each version that added something to the format. What a file of the released driver
/// holds has not changed since 0.13.0.
const V0_2_0: &str = include_str!("fixtures/v0.2.0.json");
const V0_6_0: &str = include_str!("fixtures/v0.6.0.json");
const V0_7_0: &str = include_str!("fixtures/v0.7.0.json");
const V0_8_0: &str = include_str!("fixtures/v0.8.0.json");
const V0_13_0: &str = include_str!("fixtures/v0.13.0.json");

/// A directory of its own for a test, removed at the end.
struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("intg-hass-settings-{}-{number}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).expect("a directory");
        Self(dir)
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.0.join(name), content).expect("written");
    }

    fn store(&self, variables: &[(&str, &str)]) -> SettingsStore {
        SettingsStore::new(self.0.join("home-assistant.json"), environment(variables))
    }

    /// The settings with this stored file and nothing else.
    fn load(&self, content: impl AsRef<[u8]>) -> Settings {
        self.write("home-assistant.json", content);
        self.store(&[]).load().expect("no address to refuse")
    }

    fn stored(&self) -> Value {
        let content = fs::read(self.0.join("home-assistant.json")).expect("a file");
        serde_json::from_slice(&content).expect("JSON")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn environment(variables: &[(&str, &str)]) -> Environment {
    Environment::read(|name| {
        let variable = variables.iter().find(|(known, _)| *known == name);
        variable.map(|(_, value)| (*value).to_owned())
    })
}

fn defaults() -> Settings {
    Settings {
        url: Url::parse(DEFAULT_URL).expect("a URL"),
        token: String::new(),
        connection: ConnectionSettings::default(),
    }
}

/// What the fixtures hold, from the version that has every setting.
fn of_fixtures() -> Settings {
    Settings {
        url: Url::parse(ADDRESS).expect("a URL"),
        token: "long-lived-token".to_owned(),
        connection: ConnectionSettings {
            connection_timeout: 3,
            request_timeout: 9,
            max_frame_size_kb: 2048,
            reconnect: Reconnect {
                attempts: 50,
                duration_ms: 2000,
                duration_max_ms: 60_000,
                backoff_factor: 2.0,
            },
            heartbeat: Heartbeat {
                ping_frames: true,
                interval_sec: 10,
                timeout_sec: 30,
            },
            disconnect_in_standby: false,
            disable_cert_validation: true,
        },
    }
}

/// A file with these members of `hass`.
fn with(members: &Value) -> String {
    json!({ "hass": members }).to_string()
}

#[test]
fn a_file_of_every_format_is_read_and_what_it_lacks_has_its_default() {
    let mut expected = of_fixtures();
    assert_eq!(TestDir::new().load(V0_13_0), expected);
    expected.connection.disable_cert_validation = false;
    assert_eq!(TestDir::new().load(V0_8_0), expected);
    expected.connection.disconnect_in_standby = true;
    assert_eq!(TestDir::new().load(V0_7_0), expected);
    expected.connection.request_timeout = 6;
    assert_eq!(TestDir::new().load(V0_6_0), expected);
    expected.connection.heartbeat.ping_frames = false;
    // 100 attempts were the default of that time.
    expected.connection.reconnect.attempts = 0;
    assert_eq!(TestDir::new().load(V0_2_0), expected);
}

#[test]
fn without_a_file_every_setting_has_its_default() {
    let dir = TestDir::new();
    assert_eq!(dir.store(&[]).load(), Ok(defaults()));
    assert_eq!(defaults().connection.max_frame_size_kb, 5120);
    assert!(!dir.store(&[]).access(&defaults()).is_complete());
}

#[test]
fn a_part_of_a_group_keeps_the_defaults_of_the_rest() {
    let content = with(&json!({"reconnect": {"attempts": 3}, "heartbeat": {"timeout_sec": 60}}));
    let connection = TestDir::new().load(content).connection;
    assert_eq!(connection.reconnect.attempts, 3);
    assert_eq!(connection.reconnect.duration_ms, 1000);
    assert_eq!(connection.heartbeat.interval_sec, 20);
    assert_eq!(connection.heartbeat.timeout_sec, 60);
}

#[test]
fn what_the_driver_does_not_know_is_ignored() {
    let content = json!({
        "hass": {"token": "secret", "new": [1]},
        "integration": {"http": {"port": 1}},
        "other": 5,
    });
    let mut expected = defaults();
    expected.token = "secret".to_owned();
    assert_eq!(TestDir::new().load(content.to_string()), expected);
}

#[test]
fn a_file_written_by_hand_is_read_as_by_the_released_driver() {
    let content = with(&json!({
        "connection_timeout": "10",
        "request_timeout": 7.6,
        // More than 32 bits: the setup of the released driver takes it. It is capped.
        "max_frame_size_kb": 99_999_999_999_u64,
        "disable_cert_validation": "Yes",
        "disconnect_in_standby": 0,
        "reconnect": {"attempts": "off", "backoff_factor": "2.5"},
    }));
    // As some editors store it.
    let content = [b"\xef\xbb\xbf", content.as_bytes()].concat();
    let connection = TestDir::new().load(content).connection;
    assert_eq!(connection.connection_timeout, 10);
    assert_eq!(connection.request_timeout, 8);
    assert_eq!(connection.max_frame_size_kb, 16384);
    assert!(connection.disable_cert_validation);
    assert!(!connection.disconnect_in_standby);
    assert_eq!(connection.reconnect.attempts, 0);
    assert!((connection.reconnect.backoff_factor - 2.5).abs() < f32::EPSILON);

    let twice = r#"{"hass": {"token": "first", "token": "last"}}"#;
    assert_eq!(TestDir::new().load(twice).token, "last");
}

#[test]
fn a_file_that_cannot_be_used_counts_as_none_and_stays() {
    let half = &V0_13_0[..V0_13_0.len() / 2];
    let wrong = [
        json!({"token": "secret", "connection_timeout": 256}),
        json!({"token": "secret", "connection_timeout": -1}),
        json!({"token": "secret", "request_timeout": "soon"}),
        json!({"token": "secret", "disable_cert_validation": null}),
        json!({"token": "secret", "heartbeat": 5}),
        json!({"token": ["secret"]}),
        json!({"token": "secret", "url": "ftp://ha.example.com"}),
        json!({"token": "secret", "url": "ha.example.com"}),
    ];
    let wrong = wrong.iter().map(with);
    let unreadable = ["", "[]", "{", half].map(str::to_owned);
    for content in unreadable.into_iter().chain(wrong) {
        let dir = TestDir::new();
        assert_eq!(dir.load(&content), defaults(), "{content}");
        let left = fs::read_to_string(dir.0.join("home-assistant.json"));
        assert_eq!(left.expect("a file"), content);
    }
}

#[test]
fn why_a_file_cannot_be_used_does_not_show_its_content() {
    for content in [
        r#"{"hass": {"token": ["secret-token"]}}"#,
        r#"{"hass": {"connection_timeout": "secret-token"}}"#,
        r#"{"hass": {"token": "secret-token"#,
    ] {
        let error = stored::parse(content.as_bytes()).err().expect("an error");
        assert!(!error.contains("secret-token"), "{error}");
    }
    let settings = format!("{:?}", of_fixtures());
    assert!(!settings.contains("long-lived-token"), "{settings}");
}

#[test]
fn settings_out_of_range_are_replaced_as_a_group() {
    let reconnect = |members: Value| {
        let content = with(&json!({"token": "secret", "reconnect": members}));
        let settings = TestDir::new().load(content);
        assert_eq!(settings.token, "secret");
        settings.connection.reconnect
    };
    for wrong in [
        json!({"attempts": 3, "duration_ms": 99}),
        json!({"attempts": 3, "duration_max_ms": 999}),
        json!({"attempts": 3, "backoff_factor": 0.9}),
        json!({"attempts": 3, "backoff_factor": "NaN"}),
    ] {
        assert_eq!(reconnect(wrong), Reconnect::default());
    }
    let smallest =
        json!({"attempts": 3, "duration_ms": 100, "duration_max_ms": 1000, "backoff_factor": 1});
    assert_eq!(reconnect(smallest).attempts, 3);

    let heartbeat = |interval: u64, timeout: u64| {
        let members =
            json!({"interval_sec": interval, "timeout_sec": timeout, "ping_frames": true});
        let content = with(&json!({ "heartbeat": members }));
        TestDir::new().load(content).connection.heartbeat
    };
    for (interval, timeout) in [(1, 40), (4, 40), (30, 30), (30, 4), (5, 0)] {
        assert_eq!(heartbeat(interval, timeout), Heartbeat::default());
    }
    assert_eq!(heartbeat(5, 6).interval_sec, 5);
    // Off, whatever the timeout is.
    for timeout in [0, 4, 40] {
        let off = Heartbeat {
            ping_frames: true,
            interval_sec: 0,
            timeout_sec: timeout,
        };
        assert_eq!(heartbeat(0, timeout), off);
    }
}

#[test]
fn a_setting_above_the_limit_of_the_setup_is_capped_and_the_file_is_not_changed() {
    let content = with(&json!({
        "connection_timeout": 31, "request_timeout": 255, "max_frame_size_kb": 1_000_000,
        "reconnect": {"duration_ms": 600_001, "duration_max_ms": 9_000_000, "backoff_factor": 10.5},
        "heartbeat": {"interval_sec": 100, "timeout_sec": 1000},
    }));
    let directory = TestDir::new();
    let connection = directory.load(&content).connection;
    assert_eq!(connection.connection_timeout, 30);
    assert_eq!(connection.request_timeout, 30);
    assert_eq!(connection.max_frame_size_kb, 16384);
    let reconnect = &connection.reconnect;
    let delays = (reconnect.duration_ms, reconnect.duration_max_ms);
    assert_eq!(delays, (600_000, 600_000));
    assert!((reconnect.backoff_factor - 10.0).abs() < f32::EPSILON);
    let heartbeat = &connection.heartbeat;
    assert_eq!((heartbeat.interval_sec, heartbeat.timeout_sec), (60, 300));
    let stored = directory.stored();
    assert_eq!(
        stored,
        serde_json::from_str::<Value>(&content).expect("JSON")
    );

    // Up to the limit nothing changes.
    let content = with(&json!({
        "connection_timeout": 30, "max_frame_size_kb": 16384, "reconnect": {"backoff_factor": 10},
        "heartbeat": {"interval_sec": 60, "timeout_sec": 300},
    }));
    let kept = TestDir::new().load(content).connection;
    assert_eq!(kept.heartbeat, connection.heartbeat);
    assert_eq!(kept.max_frame_size_kb, 16384);
}

#[test]
fn only_100_attempts_are_no_limit() {
    for (stored, expected) in [(100, 0), (0, 0), (99, 99), (101, 101)] {
        let content = with(&json!({"reconnect": {"attempts": stored}}));
        let connection = TestDir::new().load(content).connection;
        assert_eq!(connection.reconnect.attempts, expected);
    }
}

#[test]
fn an_address_with_an_http_scheme_is_a_websocket_address() {
    for (address, expected) in [
        ("http://hassio.local:8123/api", "ws://hassio.local:8123/api"),
        ("https://ha.example.com/a?b=c", "wss://ha.example.com/a?b=c"),
        ("HTTPS://ha.example.com:8443", "wss://ha.example.com:8443/"),
        ("ws://hassio.local:8123/api", "ws://hassio.local:8123/api"),
        ("wss://ha.example.com/api", "wss://ha.example.com/api"),
    ] {
        let url = parse_address(address).expect("valid");
        assert_eq!(url.as_str(), expected);
    }
    let error = parse_address("ftp://ha.example.com");
    assert_eq!(error, Err(AddressError::Scheme("ftp".to_owned())));
    let error = parse_address("ha.example.com");
    assert!(matches!(error, Err(AddressError::NoUrl(_))));
}

#[test]
fn the_environment_comes_before_the_file() {
    let dir = TestDir::new();
    dir.write("home-assistant.json", V0_13_0);
    let load = |variables: &[(&str, &str)]| dir.store(variables).load();
    let mut expected = of_fixtures();
    expected.url = Url::parse("ws://other.example.com/").expect("a URL");
    let address = ("UC_HASS_URL", "http://other.example.com");
    assert_eq!(load(&[address]), Ok(expected.clone()));
    expected.token = "other".to_owned();
    assert_eq!(load(&[address, ("UC_HASS_TOKEN", "other")]), Ok(expected));
    // No other setting is taken from there.
    let attempts = load(&[("UC_HASS_RECONNECT_ATTEMPTS", "5")]);
    assert_eq!(attempts, Ok(of_fixtures()));
    // An empty value is a value.
    let no_token = load(&[("UC_HASS_TOKEN", "")]).expect("the address is valid");
    assert_eq!(no_token.token, "");
}

#[test]
fn an_address_of_the_environment_that_cannot_be_used_is_an_error() {
    let dir = TestDir::new();
    dir.write("home-assistant.json", V0_13_0);
    for address in ["", "ha.example.com", "ftp://ha.example.com"] {
        let store = dir.store(&[("UC_HASS_URL", address)]);
        assert!(store.load().is_err(), "{address}");
    }
}

#[test]
fn a_valid_address_of_the_environment_makes_up_for_a_stored_one_that_is_not() {
    let dir = TestDir::new();
    let content = with(&json!({"token": "secret", "url": "ftp://ha.example.com"}));
    dir.write("home-assistant.json", content);
    let settings = dir.store(&[("UC_HASS_URL", ADDRESS)]).load();
    let settings = settings.expect("a valid address");
    assert_eq!(settings.url.as_str(), ADDRESS);
    assert_eq!(settings.token, "secret");
}

#[tokio::test]
async fn the_file_has_every_member_of_the_released_driver_in_its_form() {
    let dir = TestDir::new();
    let mut settings = of_fixtures();
    settings.token = " long-lived-token\n".to_owned();
    dir.store(&[]).store(&settings).await.expect("stored");
    let expected: Value = serde_json::from_str(V0_13_0).expect("JSON");
    assert_eq!(dir.stored(), expected);
    assert_eq!(dir.store(&[]).load(), Ok(of_fixtures()));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = fs::metadata(dir.0.join("home-assistant.json")).expect("a file");
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }
}

#[tokio::test]
async fn a_factor_is_stored_with_the_digits_it_was_given() {
    let dir = TestDir::new();
    let mut settings = defaults();
    settings.connection.reconnect.backoff_factor = 1.1;
    dir.store(&[]).store(&settings).await.expect("stored");
    let content = fs::read_to_string(dir.0.join("home-assistant.json")).expect("a file");
    assert!(content.contains("\"backoff_factor\": 1.1\n"), "{content}");
}

#[tokio::test]
async fn settings_that_cannot_be_stored_leave_the_file_as_it_was() {
    let dir = TestDir::new();
    // A directory cannot be replaced by a file.
    fs::create_dir(dir.0.join("home-assistant.json")).expect("created");
    dir.write("home-assistant.json/kept", "content");
    let store = dir.store(&[]);
    assert!(store.store(&defaults()).await.is_err());
    assert!(dir.0.join("home-assistant.json/kept").exists());
    assert_eq!(store.load(), Ok(defaults()));
}

#[tokio::test]
async fn what_the_remote_provides_comes_first_and_is_not_stored() {
    let dir = TestDir::new();
    let home = dir.0.to_str().expect("a text").to_owned();
    let store = dir.store(&[("UC_TOKENS_HOME", &home), ("UC_HASS_TOKEN", "environment")]);
    let settings = Settings {
        token: "stored".to_owned(),
        ..of_fixtures()
    };
    let access = || {
        let access = store.access(&settings);
        (access.url.to_string(), access.token)
    };
    let expected = |url: &str, token: &str| (url.to_owned(), token.to_owned());
    // Nothing yet, then each on its own.
    assert_eq!(access(), expected(ADDRESS, "stored"));
    dir.write("ws-ha-api", " provided\n");
    assert_eq!(access(), expected(ADDRESS, "provided"));
    dir.write("ws-ha-api-URL", "https://provided.example.com/api\n");
    let both = expected("wss://provided.example.com/api", "provided");
    assert_eq!(access(), both);
    // It is read anew each time.
    dir.write("ws-ha-api", "new");
    assert_eq!(access().1, "new");
    dir.write("ws-ha-api-URL", "no address");
    assert_eq!(access(), expected(ADDRESS, "new"));

    store.store(&settings).await.expect("stored");
    assert_eq!(dir.stored()["hass"]["token"], "stored");
    assert_eq!(dir.stored()["hass"]["url"], ADDRESS);
}

#[test]
fn an_address_and_a_token_are_needed() {
    let access = |url: &str, token: &str| Access {
        url: Url::parse(url).expect("a URL"),
        token: token.to_owned(),
    };
    assert!(access(ADDRESS, "secret").is_complete());
    assert!(!access(ADDRESS, "").is_complete());
    assert!(!access("unix:/run/ha", "secret").is_complete());
}
