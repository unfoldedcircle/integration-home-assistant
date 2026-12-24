// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The voice assistant: a voice command of a Remote as a run of an Assist pipeline.

mod events;
mod pipelines;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use ha_client::{Fields, HaClient, Key, RequestError, Update};
use serde_json::json;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use tracing::{debug, error, info, warn};
use ucr_integration::Text;
use ucr_integration::voice::{VoiceError, VoiceHandler, VoiceSession};

use crate::entities::Commands;
use events::{Meaning, meaning};
pub(crate) use pipelines::{ASSISTANT, Pipelines};

/// How long a voice command waits for a connection, such as after a standby.
const CONNECTION_LIMIT: Duration = Duration::from_secs(5);
/// How long Home Assistant has to accept a run, or to end it.
const LIMIT: Duration = Duration::from_secs(5);
/// How long an error can follow the end of a run that has no answer.
const LATE_ERROR: Duration = Duration::from_secs(1);
/// How many events of a run can wait. It has about 15, without the pieces of the answer.
const MAX_EVENTS: usize = 64;

/// The runs whose sessions wait for events.
type Runs = Arc<Mutex<HashMap<Key, mpsc::Sender<Update>>>>;

/// The voice assistant of Home Assistant. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Voice {
    commands: Commands,
    name: Arc<Text>,
    runs: Runs,
}

fn lock(runs: &Runs) -> MutexGuard<'_, HashMap<Key, mpsc::Sender<Update>>> {
    runs.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Voice {
    pub(crate) fn new(commands: Commands, name: Text) -> Self {
        Self {
            commands,
            name: Arc::new(name),
            runs: Runs::default(),
        }
    }

    pub(crate) fn name(&self) -> &Text {
        &self.name
    }

    /// Gives something that has happened with a run to its session.
    pub(crate) fn update(&self, key: Key, what: Update) {
        // One for each piece of an answer, which a Remote does not get.
        if let Update::Event(event) = &what
            && event["type"] == "intent-progress"
        {
            return;
        }
        let mut runs = lock(&self.runs);
        let Some(run) = runs.get(&key) else {
            debug!("an event of a voice command that is over");
            return;
        };
        if let Err(mpsc::error::TrySendError::Full(_)) = run.try_send(what) {
            error!("a voice command does not read its events: it is given up");
            runs.remove(&key);
        }
    }

    /// The connection has ended, and all runs with it.
    pub(crate) fn disconnected(&self) {
        lock(&self.runs).clear();
    }

    /// Asks Home Assistant for the run of a session.
    async fn start(&self, client: HaClient, session: &VoiceSession) -> Result<Run, VoiceError> {
        let end = if session.wants_speech_response() {
            "tts"
        } else {
            "intent"
        };
        let mut request = Fields::new();
        request.insert("start_stage".into(), "stt".into());
        request.insert("end_stage".into(), end.into());
        let input = json!({"sample_rate": session.audio().sample_rate});
        request.insert("input".into(), input);
        request.insert("timeout".into(), session.timeout().as_secs().into());
        if let Some(profile) = session.profile_id() {
            request.insert("pipeline".into(), profile.into());
        }
        let (sender, updates) = mpsc::channel(MAX_EVENTS);
        let key = client.new_key();
        // Before the request, so that nothing of it is lost.
        lock(&self.runs).insert(key, sender);
        let run = Run {
            key,
            client,
            runs: self.runs.clone(),
            updates,
            speaking: true,
        };
        let kind = "assist_pipeline/run";
        let sent = run.client.subscribe(key, kind, request, LIMIT).await;
        sent.map_err(|error| unavailable(&error))?;
        Ok(run)
    }
}

/// Home Assistant cannot do it.
fn unavailable(error: &RequestError) -> VoiceError {
    VoiceError::service_unavailable(error.to_string())
}

impl VoiceHandler for Voice {
    async fn session(&self, mut session: VoiceSession) -> Result<(), VoiceError> {
        let id = session.session_id();
        info!(
            session = id,
            profile = session.profile_id(),
            "voice command"
        );
        let client = tokio::select! {
            () = session.aborted() => return Err(VoiceError::aborted()),
            client = self.commands.connected(CONNECTION_LIMIT) => client,
        };
        let missing = || VoiceError::service_unavailable("Home Assistant is not connected");
        let client = client.ok_or_else(missing)?;
        let mut run = self.start(client, &session).await?;
        let server = self.commands.server();
        let result = run.follow(&mut session, &server).await;
        if let Err(error) = &result {
            warn!(session = id, %error, "the voice command has failed");
        }
        result
    }
}

/// A run of an Assist pipeline. It is given up when this is dropped.
struct Run {
    key: Key,
    client: HaClient,
    runs: Runs,
    updates: mpsc::Receiver<Update>,
    /// The user can still say something: Home Assistant has not enough to carry out.
    speaking: bool,
}

/// What a session waits for.
enum Next {
    Update(Option<Update>),
    Audio(Option<Bytes>),
    /// No error has followed the end of the run.
    Over,
}

impl Run {
    /// Passes on the audio, and reports what comes from Home Assistant until the end of the run.
    async fn follow(&mut self, session: &mut VoiceSession, server: &str) -> Result<(), VoiceError> {
        // The handler of the audio, until the user has released the button.
        let mut audio = None;
        let mut answered = false;
        let mut over: Option<Instant> = None;
        loop {
            let next = tokio::select! {
                // What has happened with the run comes before more audio for it.
                biased;
                update = self.updates.recv() => Next::Update(update),
                // A run that was asked for while the connection was being closed.
                () = self.client.closed() => Next::Update(None),
                chunk = next_chunk(session, audio.is_some()) => Next::Audio(chunk?),
                () = sleep_until(over.unwrap_or_else(Instant::now)), if over.is_some() => Next::Over,
            };
            let event = match next {
                Next::Update(Some(Update::Event(event))) => event,
                Next::Update(Some(Update::Started)) => continue,
                Next::Update(Some(Update::Refused(error))) => {
                    self.speaking = false;
                    return Err(unavailable(&error));
                }
                Next::Update(None) => {
                    let lost = "the connection to Home Assistant has ended";
                    return Err(VoiceError::service_unavailable(lost));
                }
                Next::Audio(chunk) => {
                    self.pass_on(&mut audio, chunk).await?;
                    continue;
                }
                Next::Over => return Ok(()),
            };
            match meaning(&event, server) {
                Meaning::Listening(handler) => {
                    audio = Some(handler);
                    session.ready().await?;
                }
                Meaning::Heard => self.speaking = false,
                Meaning::Transcript(text) => {
                    self.speaking = false;
                    session.transcript(text).await?;
                }
                Meaning::Answer(answer) => {
                    answered = true;
                    if let Some((success, text)) = answer {
                        session.text_response(success, text).await?;
                    }
                }
                Meaning::Speech { url, mime_type } => {
                    session.speech_response(url, mime_type).await?;
                }
                Meaning::Failed(error) => {
                    self.speaking = false;
                    return Err(error);
                }
                Meaning::Ended => {
                    self.speaking = false;
                    if answered {
                        return Ok(());
                    }
                    // Its time limit is reported after the end.
                    over = Some(Instant::now() + LATE_ERROR);
                }
                Meaning::Nothing => {}
            }
        }
    }

    /// Passes on audio. Without any, the user has released the button.
    async fn pass_on(
        &mut self,
        audio: &mut Option<u8>,
        chunk: Option<Bytes>,
    ) -> Result<(), VoiceError> {
        let Some(handler) = *audio else {
            return Ok(());
        };
        if chunk.is_none() {
            *audio = None;
            self.speaking = false;
        }
        let audio = chunk.unwrap_or_default();
        let sent = self.client.send_audio(handler, &audio).await;
        sent.map_err(|error| unavailable(&error))
    }
}

/// The next audio of a session that is ready. Otherwise only the end of the session: asking for audio
/// makes it ready.
async fn next_chunk(session: &mut VoiceSession, ready: bool) -> Result<Option<Bytes>, VoiceError> {
    if ready {
        return session.next_chunk().await;
    }
    session.aborted().await;
    Err(VoiceError::aborted())
}

impl Drop for Run {
    /// Also when the SDK ends the session. While the user speaks, the run is cancelled: Home Assistant
    /// would carry out half a sentence. After that it goes on.
    fn drop(&mut self) {
        lock(&self.runs).remove(&self.key);
        let (client, key, cancel) = (self.client.clone(), self.key, self.speaking);
        tokio::spawn(async move {
            let done = if cancel {
                client.unsubscribe(key, LIMIT).await
            } else {
                client.forget(key).await
            };
            if let Err(error) = done {
                debug!(%error, cancel, "a voice command cannot be ended in Home Assistant");
            }
        });
    }
}
