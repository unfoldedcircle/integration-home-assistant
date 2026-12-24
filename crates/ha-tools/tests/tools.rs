// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The programs themselves, with a simulated Home Assistant.

use std::path::PathBuf;
use std::process::{Command, Output};

use fake_ha::{Activity, FakeHa, Pipeline, Stage, VoiceScript};
use hound::{SampleFormat, WavSpec, WavWriter};
use serde_json::json;

const TOKEN: &str = "test-token";

/// Runs a program in an empty directory of its own.
async fn run(program: &str, name: &str, args: &[&str]) -> (Output, String) {
    let mut command = Command::new(program);
    let variables =
        "UC_HASS_URL UC_HASS_TOKEN UC_TOKENS_HOME UC_CONFIG_HOME UC_USER_CFG_FILENAME RUST_LOG";
    for name in variables.split(' ').chain(["JOURNAL_STREAM"]) {
        command.env_remove(name);
    }
    command.args(args).current_dir(directory(name));
    let output = tokio::task::spawn_blocking(move || command.output());
    let output = output.await.expect("run").expect("the program starts");
    let log = String::from_utf8_lossy(&output.stdout).into_owned();
    (output, log)
}

fn directory(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&path).expect("a directory");
    path
}

async fn ha_test(name: &str, args: &[&str]) -> (Output, String) {
    run(env!("CARGO_BIN_EXE_sdk-ha-test"), name, args).await
}

#[tokio::test]
async fn ha_test_shows_the_entities() {
    let ha = FakeHa::start().await;
    ha.set_state("switch.desk_lamp", "off", json!({}));
    let (output, log) = ha_test("entities", &["-u", &ha.url(), "-t", TOKEN]).await;
    assert_eq!(output.status.code(), Some(0), "{log}");
    assert!(log.contains("get_states"), "the messages: {log}");
    assert!(log.contains("the connection works: 1 entities"), "{log}");
    assert!(!log.contains(TOKEN));
}

#[tokio::test]
async fn ha_test_ends_at_once_with_a_wrong_token() {
    let ha = FakeHa::start().await;
    let (output, log) = ha_test("wrong", &["-u", &ha.url(), "-t", "wrong-token"]).await;
    assert_eq!(output.status.code(), Some(1), "{log}");
    assert!(!log.contains("not done after"), "{log}");
}

#[tokio::test]
async fn ha_test_needs_a_token() {
    let (output, log) = ha_test("no-token", &["-u", "ws://127.0.0.1:9/api/websocket"]).await;
    assert_eq!(output.status.code(), Some(1), "{log}");
    assert!(log.contains("token of Home Assistant is missing"), "{log}");
}

/// The component of Home Assistant would take the tool for a Remote.
#[tokio::test]
async fn ha_test_gives_the_component_no_name() {
    let ha = FakeHa::builder().component().start().await;
    ha.set_state("switch.desk_lamp", "off", json!({}));
    let (output, log) = ha_test("component", &["-u", &ha.url(), "-t", TOKEN]).await;
    assert_eq!(output.status.code(), Some(0), "{log}");
    let messages = ha.record().into_iter();
    let messages = messages.filter_map(|entry| match entry.activity {
        Activity::Message(message) => Some(message),
        _ => None,
    });
    let names = messages.filter_map(|message| message["data"].get("client_id").cloned());
    let names: Vec<_> = names.collect();
    assert!(
        !names.is_empty() && names.iter().all(|name| name == ""),
        "{names:?}"
    );
}

/// Runs a voice command with a second of silence in the working directory.
async fn voice_command(name: &str, ha: &FakeHa) -> (Output, String) {
    let format = WavSpec {
        channels: 1,
        sample_rate: 8000,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let file = directory(name).join("voice_command.wav");
    let mut file = WavWriter::create(file, format).expect("a file");
    for _ in 0..format.sample_rate {
        file.write_sample(0i16).expect("written");
    }
    file.finalize().expect("written");
    let program = env!("CARGO_BIN_EXE_sdk-voice-command");
    run(program, name, &["--url", &ha.url(), "--token", TOKEN]).await
}

#[tokio::test]
async fn a_voice_command_is_spoken_and_answered() {
    let ha = FakeHa::start().await;
    ha.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    let (output, log) = voice_command("voice", &ha).await;
    assert_eq!(output.status.code(), Some(0), "{log}");
    assert!(log.contains("text_response"), "{log}");
    let runs = ha.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].audio.len(), 16000);
    assert_eq!(
        ha.messages("assist_pipeline/run")[0]["input"],
        json!({"sample_rate": 8000})
    );
}

#[tokio::test]
async fn a_voice_command_that_fails_is_an_error() {
    let ha = FakeHa::start().await;
    ha.set_pipelines(vec![Pipeline::new("p1", "Home", "en")], "p1");
    ha.set_voice(VoiceScript {
        failure: Some((Stage::Intent, "intent-failed".into(), "Why".into())),
        ..VoiceScript::default()
    });
    let (output, log) = voice_command("voice-fails", &ha).await;
    assert_eq!(output.status.code(), Some(1), "{log}");
    assert!(log.contains("INTENT_FAILED"), "{log}");
}
