// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Voice: the Assist pipelines and their runs.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::FakeHa;
use crate::entities::Subscription;
use crate::schema::{Kind, check};
use crate::server::State;

/// The messages this module answers.
pub(crate) const MESSAGES: &[&str] = &["assist_pipeline/pipeline/list", "assist_pipeline/run"];

/// The pipelines and their runs.
#[derive(Debug, Default)]
pub(crate) struct Assist {
    pipelines: Vec<Pipeline>,
    preferred: Option<String>,
    script: VoiceScript,
    runs: Vec<RunState>,
    /// The handlers for audio each connection has used.
    handlers: BTreeMap<usize, u8>,
    conversations: u64,
    /// The end of the audio is not answered.
    slow: bool,
}

/// An Assist pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Pipeline {
    id: String,
    name: String,
    language: String,
    stt_engine: Option<String>,
    tts_engine: Option<String>,
}

impl Pipeline {
    /// A pipeline that understands speech and answers with speech.
    pub fn new(id: &str, name: &str, language: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            language: language.to_owned(),
            stt_engine: Some("stt.fake".to_owned()),
            tts_engine: Some("tts.fake".to_owned()),
        }
    }

    /// Without speech recognition: only for text.
    #[must_use]
    pub fn without_stt(mut self) -> Self {
        self.stt_engine = None;
        self
    }

    /// Without a spoken answer.
    #[must_use]
    pub fn without_tts(mut self) -> Self {
        self.tts_engine = None;
        self
    }

    fn listed(&self) -> Value {
        let language_of = |engine: &Option<String>| engine.as_ref().map(|_| &self.language);
        json!({
            "conversation_engine": "conversation.home_assistant",
            "conversation_language": self.language,
            "id": self.id,
            "language": self.language,
            "name": self.name,
            "stt_engine": self.stt_engine,
            "stt_language": language_of(&self.stt_engine),
            "tts_engine": self.tts_engine,
            "tts_language": language_of(&self.tts_engine),
            "tts_voice": null,
            "wake_word_entity": null,
            "wake_word_id": null,
            "prefer_local_intents": false,
        })
    }
}

/// A stage after the start of a run in which it can fail.
///
/// A run whose speech output does not work is refused at its start: use
/// [`answer_once`](FakeHa::answer_once) with the error `tts-not-supported`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The recognition of the speech.
    Stt,
    /// The recognition of what the user wants.
    Intent,
}

/// What the runs that start from now on hear and answer.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceScript {
    /// The recognised text. Without one, the run ends with the error `stt-no-text-recognized`.
    pub heard: String,
    /// The answer. An empty one is not spoken.
    pub answer: String,
    /// The type of the answer: `action_done`, `query_answer` or `error`.
    pub response_type: String,
    /// The address of the spoken answer.
    pub speech_url: String,
    /// The stage that fails, with the code and the text of the error.
    pub failure: Option<(Stage, String, String)>,
}

impl Default for VoiceScript {
    fn default() -> Self {
        Self {
            heard: "turn on the kitchen light".into(),
            answer: "Turned on the light".into(),
            response_type: "action_done".into(),
            speech_url: "/api/tts_proxy/fake.mp3".into(),
            failure: None,
        }
    }
}

/// A run of a pipeline, as the test sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The number of its connection.
    pub connection: usize,
    /// The identifier of the request that started it.
    pub id: u64,
    /// The first byte of its audio messages.
    pub handler: u8,
    /// The audio it got while it listened.
    pub audio: Vec<u8>,
    /// Whether it is over.
    pub finished: bool,
}

/// The last stage a client asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    Stt,
    Intent,
    Tts,
}

#[derive(Debug, Clone)]
struct RunState {
    run: Run,
    last: Last,
    language: String,
    conversation: String,
    device: Value,
    script: VoiceScript,
}

impl RunState {
    fn is(&self, connection: usize, id: u64) -> bool {
        self.run.connection == connection && self.run.id == id
    }

    /// The spoken answer. Its address is known from the start of the run.
    fn speech(&self) -> Value {
        json!({"token": "fake.mp3", "url": self.script.speech_url, "mime_type": "audio/mpeg"})
    }
}

impl Assist {
    /// The runs of a connection end with it.
    pub(crate) fn disconnected(&mut self, connection: usize) {
        self.handlers.remove(&connection);
        for state in &mut self.runs {
            state.run.finished |= state.run.connection == connection;
        }
    }

    fn open_runs(&self) -> Vec<RunState> {
        let open = self.runs.iter().filter(|state| !state.run.finished);
        open.cloned().collect()
    }

    /// The conversation of a run: an own identifier of the client is kept, one in the form of Home
    /// Assistant only if it is known.
    fn conversation(&mut self, wanted: Option<&str>) -> String {
        if let Some(wanted) = wanted
            && (wanted.len() != 26 || self.runs.iter().any(|run| run.conversation == wanted))
        {
            return wanted.to_owned();
        }
        self.conversations += 1;
        format!("01FAKEC{:019}", self.conversations)
    }
}

/// What a test does with the pipelines.
impl FakeHa {
    /// The pipelines, and the identifier of the preferred one.
    pub fn set_pipelines(&self, pipelines: Vec<Pipeline>, preferred: &str) {
        let mut state = self.state();
        state.assist.pipelines = pipelines;
        state.assist.preferred = Some(preferred.to_owned());
    }

    /// What the runs that start from now on hear and answer.
    pub fn set_voice(&self, script: VoiceScript) {
        self.state().assist.script = script;
    }

    /// From now on the end of the audio is not answered, until [`end_speech`](Self::end_speech): a
    /// speech recognition that takes its time.
    pub fn take_time(&self) {
        self.state().assist.slow = true;
    }

    /// Every run so far.
    pub fn runs(&self) -> Vec<Run> {
        let state = self.state();
        state.assist.runs.iter().map(|s| s.run.clone()).collect()
    }

    /// The user stops speaking: the open runs hear the silence, answer, and end, while the client
    /// may still send audio. This is the normal end of the speech. A client that ends the audio
    /// before gets no `stt-vad-end`.
    pub fn end_speech(&self) {
        let mut state = self.state();
        for run in state.assist.open_runs() {
            // 16 kHz, 16 bit, mono
            let heard = json!({"timestamp": run.run.audio.len() / 32});
            state.pipeline_event(&run.run, "stt-vad-end", &heard);
            state.answer_speech(&run);
        }
    }

    /// Lets the open runs reach their time limit: `run-end`, and `error` after it.
    pub fn time_out_runs(&self) {
        let mut state = self.state();
        for RunState { run, .. } in state.assist.open_runs() {
            state.end_run(&run);
            let error = json!({"code": "timeout", "message": "Timeout running pipeline"});
            state.pipeline_event(&run, "error", &error);
        }
    }
}

impl State {
    pub(crate) fn assist_message(
        &mut self,
        connection: usize,
        id: u64,
        kind: &str,
        message: &Value,
    ) -> Result<(), String> {
        if kind == "assist_pipeline/run" {
            return self.start_run(connection, id, message);
        }
        check(message, &[], &[])?;
        let pipelines: Vec<Value> = self.assist.pipelines.iter().map(Pipeline::listed).collect();
        let list = json!({"pipelines": pipelines, "preferred_pipeline": self.assist.preferred});
        self.result(connection, id, &list);
        Ok(())
    }

    fn start_run(&mut self, connection: usize, id: u64, message: &Value) -> Result<(), String> {
        check(
            message,
            &[("start_stage", Kind::Text), ("end_stage", Kind::Text)],
            &[
                ("input", Kind::Object),
                ("pipeline", Kind::Text),
                ("conversation_id", Kind::TextOrNull),
                ("device_id", Kind::TextOrNull),
                ("timeout", Kind::Number),
            ],
        )?;
        let last = match message["end_stage"].as_str() {
            Some("stt") => Last::Stt,
            Some("intent") => Last::Intent,
            Some("tts") => Last::Tts,
            _ => return Err("not a valid value for data['end_stage']".into()),
        };
        if message["start_stage"] != "stt" {
            return Err("fake-ha simulates only runs that start with the stage stt".into());
        }
        if !message["input"]["sample_rate"].is_u64() {
            return Err("required key not provided @ data['input']['sample_rate']".into());
        }
        let wanted = message["pipeline"].as_str();
        let wanted = wanted.or(self.assist.preferred.as_deref()).unwrap_or("");
        let Some(pipeline) = self.assist.pipelines.iter().find(|p| p.id == wanted) else {
            let text = format!("Pipeline not found: id={wanted}");
            self.error(connection, id, "pipeline-not-found", &text);
            return Ok(());
        };
        let missing = if pipeline.stt_engine.is_none() {
            Some("the pipeline does not support speech-to-text")
        } else if last == Last::Tts && pipeline.tts_engine.is_none() {
            Some("the pipeline does not support text-to-speech")
        } else {
            None
        };
        if let Some(missing) = missing {
            self.error(connection, id, "validation-error", missing);
            return Ok(());
        }
        let pipeline = pipeline.clone();
        let handler = self.assist.handlers.entry(connection).or_default();
        *handler = handler.saturating_add(1);
        let run = Run {
            connection,
            id,
            handler: *handler,
            audio: Vec::new(),
            finished: false,
        };
        let conversation = message["conversation_id"].as_str();
        let state = RunState {
            run: run.clone(),
            last,
            language: pipeline.language.clone(),
            conversation: self.assist.conversation(conversation),
            device: message["device_id"].clone(),
            script: self.assist.script.clone(),
        };
        self.assist.runs.push(state.clone());
        self.result(connection, id, &Value::Null);
        self.subscribe(connection, id, Subscription::Run);

        let timeout = message.get("timeout").cloned();
        let mut start = json!({
            "pipeline": pipeline.id,
            "language": pipeline.language,
            "conversation_id": state.conversation,
            "runner_data": {
                "stt_binary_handler_id": run.handler,
                "timeout": timeout.unwrap_or(json!(300)),
            },
        });
        if last == Last::Tts {
            start["tts_output"] = state.speech();
            start["tts_output"]["stream_response"] = false.into();
        }
        self.pipeline_event(&run, "run-start", &start);
        let start = json!({
            "engine": pipeline.stt_engine,
            "metadata": {
                "language": pipeline.language,
                "format": "wav",
                "codec": "pcm",
                "bit_rate": 16,
                "sample_rate": 16000,
                "channel": 1,
            },
            "audio_processing": {
                "requires_external_vad": true,
                "prefers_auto_gain_enabled": true,
                "prefers_noise_reduction_enabled": true,
            },
        });
        self.pipeline_event(&run, "stt-start", &start);
        Ok(())
    }

    /// Audio of a client. Without an open run for the handler it is ignored.
    pub(crate) fn audio(&mut self, connection: usize, handler: u8, audio: &[u8]) {
        let Some(state) = self.assist.runs.iter_mut().find(|state| {
            let run = &state.run;
            run.connection == connection && run.handler == handler && !run.finished
        }) else {
            return;
        };
        let first = state.run.audio.is_empty();
        state.run.audio.extend_from_slice(audio);
        let state = state.clone();
        if audio.is_empty() {
            if !self.assist.slow {
                self.answer_speech(&state);
            }
        } else if first {
            self.pipeline_event(&state.run, "stt-vad-start", &json!({"timestamp": 0}));
        }
    }

    /// The stages after the speech, and the end of the run.
    fn answer_speech(&mut self, state: &RunState) {
        if let Err((code, text)) = self.stages(state) {
            let error = json!({"code": code, "message": text});
            self.pipeline_event(&state.run, "error", &error);
        }
        self.end_run(&state.run);
    }

    /// The stages after the speech, up to the last one or the one that fails.
    fn stages(&self, state: &RunState) -> Result<(), (String, String)> {
        let RunState { run, script, .. } = state;
        let reach = |stage| match &script.failure {
            Some((failing, code, text)) if *failing == stage => Err((code.clone(), text.clone())),
            _ => Ok(()),
        };
        reach(Stage::Stt)?;
        if script.heard.trim().is_empty() {
            let text = "No text recognized".to_owned();
            return Err(("stt-no-text-recognized".to_owned(), text));
        }
        let heard = json!({"stt_output": {"text": script.heard}});
        self.pipeline_event(run, "stt-end", &heard);
        if state.last == Last::Stt {
            return Ok(());
        }

        let start = json!({
            "engine": "conversation.home_assistant",
            "language": state.language,
            "intent_input": script.heard,
            "conversation_id": state.conversation,
            "device_id": state.device,
            "satellite_id": null,
            "prefer_local_intents": false,
        });
        self.pipeline_event(run, "intent-start", &start);
        reach(Stage::Intent)?;
        let delta = json!({"chat_log_delta": {"role": "assistant", "content": script.answer}});
        self.pipeline_event(run, "intent-progress", &delta);
        let data = if script.response_type == "error" {
            json!({"code": "no_intent_match"})
        } else {
            json!({"success": [], "failed": []})
        };
        let response = json!({
            "speech": {"plain": {"speech": script.answer, "extra_data": null}},
            "card": {},
            "language": state.language,
            "response_type": script.response_type,
            "data": data,
        });
        let output = json!({
            "response": response,
            "conversation_id": state.conversation,
            "continue_conversation": false,
        });
        let end = json!({"processed_locally": true, "intent_output": output});
        self.pipeline_event(run, "intent-end", &end);
        if state.last == Last::Intent || script.answer.trim().is_empty() {
            return Ok(());
        }

        let start = json!({
            "engine": "tts.fake",
            "language": state.language,
            "voice": null,
            "tts_input": script.answer,
            "acknowledge_override": false,
        });
        self.pipeline_event(run, "tts-start", &start);
        let mut output = state.speech();
        output["media_id"] = "media-source://tts/-stream-/fake.mp3".into();
        self.pipeline_event(run, "tts-end", &json!({"tts_output": output}));
        Ok(())
    }

    /// Ends the run of a request, if it is still open: the client has unsubscribed.
    pub(crate) fn cancel_run(&mut self, connection: usize, id: u64) {
        let runs = self.assist.open_runs();
        if let Some(state) = runs.iter().find(|state| state.is(connection, id)) {
            self.end_run(&state.run);
        }
    }

    fn end_run(&mut self, run: &Run) {
        let runs = &mut self.assist.runs;
        if let Some(state) = runs.iter_mut().find(|s| s.is(run.connection, run.id)) {
            state.run.finished = true;
        }
        self.pipeline_event(run, "run-end", &Value::Null);
    }

    fn pipeline_event(&self, run: &Run, kind: &str, data: &Value) {
        let event = json!({"type": kind, "data": data, "timestamp": self.entities.now()});
        self.event(run.connection, run.id, &event);
    }
}
