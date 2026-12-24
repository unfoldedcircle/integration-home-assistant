// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Sends a recorded voice command to Home Assistant Assist.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use ha_tools::{Connection, Failure, Session};
use hound::{SampleFormat, WavReader, WavSpec};
use serde_json::json;
use tracing::info;

const SESSION: u32 = 1;
/// The limit of the voice command, in seconds.
const TIMEOUT: u32 = 10;
/// How much audio is sent at once, and how often: faster than it is spoken.
const CHUNK: usize = 4096;
const PAUSE: Duration = Duration::from_millis(100);

/// Home Assistant voice command test
#[derive(Parser)]
#[command(name = "voice-command", version = intg_hass::APP_VERSION, author = "Unfolded Circle ApS")]
struct Options {
    #[command(flatten)]
    connection: Connection,
    /// WAV file containing the voice command. Must be mono, 8 or 16 kHz, 16-bit signed PCM
    #[arg(short, long, default_value = "voice_command.wav")]
    audio_file: PathBuf,
    /// Request a speech response from the Assist pipeline
    #[arg(short, long)]
    speech_response: bool,
}

fn main() -> ExitCode {
    ha_tools::run(speak(Options::parse()))
}

async fn speak(options: Options) -> Result<(), Failure> {
    let (sample_rate, audio) = read(&options.audio_file)?;
    let mut session = Session::start(options.connection).await?;
    let entities = session.entities().await?;
    if !entities
        .iter()
        .any(|entity| entity["entity_id"] == "assist")
    {
        return Err("Home Assistant has no Assist pipeline that understands speech".into());
    }

    let remote = &mut session.remote;
    let command = json!({
        "entity_type": "voice_assistant",
        "entity_id": "assist",
        "cmd_id": "voice_start",
        "params": {
            "session_id": SESSION,
            "audio_cfg": {"channels": 1, "sample_rate": sample_rate, "sample_format": "I16"},
            "speech_response": options.speech_response,
            "timeout": TIMEOUT,
        },
    });
    let answer = remote.request("entity_command", Some(command)).await?;
    if answer["code"] != 200 {
        return Err(format!("the voice command was refused: {answer}").into());
    }
    loop {
        let event = remote.expect_event("assistant_event").await?["msg_data"].take();
        info!("voice event: {event}");
        match event["type"].as_str() {
            Some("ready") => {
                remote.voice_begin(SESSION, 1, sample_rate, "I16").await?;
                for chunk in audio.chunks(CHUNK) {
                    remote.voice_data(SESSION, chunk).await?;
                    tokio::time::sleep(PAUSE).await;
                }
                remote.voice_end(SESSION).await?;
            }
            Some("finished") => break,
            Some("error") => return Err("the voice command has failed".into()),
            _ => {}
        }
    }
    session.end().await
}

/// The sample rate and the samples of an audio file, as a Remote sends them.
fn read(file: &Path) -> Result<(u32, Vec<u8>), Failure> {
    let problem = |error: hound::Error| format!("{}: {error}", file.display());
    let mut reader = WavReader::open(file).map_err(problem)?;
    let spec = reader.spec();
    let supported = WavSpec {
        channels: 1,
        sample_rate: if spec.sample_rate == 8000 {
            8000
        } else {
            16000
        },
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    if spec != supported {
        let file = file.display();
        return Err(format!("{file} is not mono, 8 or 16 kHz, 16-bit signed PCM").into());
    }
    let mut audio = Vec::new();
    for sample in reader.samples::<i16>() {
        audio.extend(sample.map_err(problem)?.to_le_bytes());
    }
    Ok((spec.sample_rate, audio))
}
