# voice-assist Specification

## Purpose

A user speaks a command into the Remote, and Home Assistant Assist carries it out. This capability
defines the voice assistant entity the driver offers for Assist, a voice session from the command
`voice_start` to its end, how the audio of the Remote reaches Home Assistant, and which events of
an Assist pipeline the Remote is told. That the entity is offered and when the pipelines are read
is defined by `entity-catalog`, the requests and binary messages towards Home Assistant by
`home-assistant-connection`.

## Requirements

### Requirement: Only pipelines with speech-to-text are used

Of the Assist pipelines Home Assistant lists, the driver SHALL use those that have a speech-to-text
engine, a `stt_engine` that is not empty, and SHALL leave out the others. A `preferred_pipeline`
of Home Assistant that is left out SHALL count as no preferred pipeline. When no pipeline is
left, the voice assistant entity SHALL NOT be offered.

#### Scenario: Pipeline without speech-to-text

- **GIVEN** Home Assistant has one Assist pipeline, without a speech-to-text engine
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds no voice assistant entity

#### Scenario: One of two pipelines

- **GIVEN** Home Assistant has a pipeline with a speech-to-text engine and one without
- **WHEN** a Remote asks for the available entities
- **THEN** the entity `assist` is offered with one profile, that of the pipeline with speech-to-text

### Requirement: The entity has a name, an icon and the state ON

The entity `assist` SHALL have a name in English and in every other language the driver has a
text for, the icon `uc:microphone`, and the attribute `state` with the value `ON`, in the
available entities and in the entity states. The driver SHALL NOT report a change of this entity.

#### Scenario: Entity of Assist

- **GIVEN** Home Assistant has an Assist pipeline with a speech-to-text engine
- **WHEN** a Remote asks for the available entities
- **THEN** the entity `assist` has an English name, the icon `uc:microphone` and the state `ON`

### Requirement: Each pipeline is a profile of the entity

The option `profiles` of the entity SHALL hold one profile for each pipeline: `id` is the
identifier of the pipeline, `name` its name and `language` its language. The `features` of a
profile SHALL be `transcription` and `response_text`, and `response_speech` as well when the
pipeline has a text-to-speech engine.

#### Scenario: Two pipelines

- **GIVEN** the pipelines "Home" in `en` with a text-to-speech engine and "Zuhause" in `de` without one
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has two profiles with these names and languages, and only the profile "Home" has the feature `response_speech`

### Requirement: The preferred pipeline gives the preferred profile and the features of the entity

The option `preferred_profile` SHALL be the identifier of the preferred pipeline of Home
Assistant, and SHALL be left out when there is none. The features of the entity SHALL be
`transcription` and `response_text`, and `response_speech` as well when the preferred pipeline
has a text-to-speech engine.

#### Scenario: Preferred pipeline with a spoken answer

- **GIVEN** the preferred pipeline of Home Assistant has a text-to-speech engine
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the features `transcription`, `response_text` and `response_speech`, and its preferred profile is that pipeline

#### Scenario: No preferred pipeline

- **GIVEN** Home Assistant names no preferred pipeline, and every pipeline has a text-to-speech engine
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no preferred profile and not the feature `response_speech`

### Requirement: The entity asks for mono audio of 16 kHz in 16 bit

The option `audio_cfg` of the entity SHALL ask for one channel, a sample rate of 16000 Hz and the
sample format `I16`.

#### Scenario: Audio configuration

- **WHEN** a Remote asks for the available entities and Assist is set up
- **THEN** the option `audio_cfg` of the entity `assist` holds 1 channel, the sample rate 16000 and the sample format `I16`

### Requirement: Pipelines that cannot be read leave the entity as it was

When Home Assistant answers the request for the pipelines with an error, or not within 5
seconds, the driver SHALL build the entity from the pipelines it read last. It SHALL offer no
voice assistant entity when it has read none since its connection was started.

#### Scenario: Request fails after a success

- **GIVEN** the driver read two pipelines with an earlier request
- **WHEN** a Remote asks for the available entities and Home Assistant answers the request for the pipelines with an error
- **THEN** the entity `assist` is offered with the two profiles of before

#### Scenario: First request fails

- **GIVEN** a Home Assistant version without Assist, which does not know the request for the pipelines
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the other entities and no voice assistant entity

### Requirement: The command voice_start starts a pipeline run

For the command `voice_start` the driver SHALL send Home Assistant `assist_pipeline/run` with
`start_stage` `stt`, and with `input.sample_rate`: the `sample_rate` of the parameter `audio_cfg`,
or 16000 without it. `end_stage` SHALL be `tts` when the parameter `speech_response` is true, and
`intent` otherwise.

#### Scenario: Command without a spoken answer

- **WHEN** a Remote sends `voice_start` with the session identifier 8 and no other parameter
- **THEN** the driver sends `assist_pipeline/run` with `start_stage` `stt`, `end_stage` `intent` and `input.sample_rate` 16000

#### Scenario: Command with a spoken answer

- **WHEN** a Remote sends `voice_start` with `speech_response` true and an `audio_cfg` with the sample rate 8000
- **THEN** the driver sends `assist_pipeline/run` with `end_stage` `tts` and `input.sample_rate` 8000

### Requirement: The profile and the timeout of voice_start are passed on

The driver SHALL send the parameter `profile_id` as `pipeline` and the parameter `timeout`, a
whole number of seconds, as `timeout` of `assist_pipeline/run`. It SHALL leave each of them out
when the command does not have the parameter, so that Home Assistant uses its preferred pipeline
and its own time limit.

#### Scenario: Chosen profile and timeout

- **WHEN** a Remote sends `voice_start` with `profile_id` `01abc` and `timeout` 20
- **THEN** the run request holds `pipeline` `01abc` and `timeout` 20

#### Scenario: Neither of them

- **WHEN** a Remote sends `voice_start` without `profile_id` and `timeout`
- **THEN** the run request holds neither `pipeline` nor `timeout`

### Requirement: voice_start needs a session identifier

The parameter `session_id`, a whole number, SHALL name the session: the driver SHALL send it with
every event of the session, and take the audio that carries it. A command without parameters or
without `session_id` SHALL be answered with the result code 400 `BAD_REQUEST`, and nothing SHALL
be sent to Home Assistant.

#### Scenario: No session identifier

- **WHEN** a Remote sends `voice_start` with an `audio_cfg` and no `session_id`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and no run request is sent

### Requirement: voice_start is answered when Home Assistant has accepted the run

The driver SHALL answer `voice_start` with success when Home Assistant answered the run request
with success. An error `pipeline-not-found` SHALL be answered with the result code 404
`NOT_FOUND`, another error with 503 `SERVICE_UNAVAILABLE` and the code and message of Home
Assistant, and no answer of Home Assistant within 5 seconds with 503 `SERVICE_UNAVAILABLE`.
After such an answer the driver SHALL report no event of that run.

#### Scenario: Run accepted

- **WHEN** Home Assistant answers the run request with success
- **THEN** the Remote gets the answer to `voice_start` with the result code 200

#### Scenario: Unknown profile

- **WHEN** a Remote sends `voice_start` with a `profile_id` Home Assistant does not know, and Home Assistant answers with the error `pipeline-not-found`
- **THEN** the command is answered with 404 `NOT_FOUND`

#### Scenario: No answer

- **WHEN** Home Assistant does not answer the run request within 5 seconds
- **THEN** the command is answered with 503 `SERVICE_UNAVAILABLE`

### Requirement: voice_start is the only command

Another command than `voice_start` for an entity of the type voice assistant SHALL be answered
with the result code 400 `BAD_REQUEST`.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `voice_end` for the entity `assist`
- **THEN** the command is answered with 400 `BAD_REQUEST`

### Requirement: The start of a run makes the session ready

For the event `run-start` of a run, the driver SHALL send the Remote an `assistant_event` of the
type `ready` with the entity identifier and the session identifier of the command, and SHALL take
`runner_data.stt_binary_handler_id` of the event as the prefix of the audio of that session.

#### Scenario: Run started

- **GIVEN** a Remote started the session 8 for the entity `assist`
- **WHEN** Home Assistant sends `run-start` with the handler identifier 1
- **THEN** the Remote gets `assistant_event` `ready` for `assist` and the session 8

### Requirement: The audio of the Remote is passed on unchanged

The audio of a session arrives in binary messages of the Integration API: `voice_begin`, then
`voice_data` with the samples, then `voice_end`. For each `voice_data` the driver SHALL send Home
Assistant one binary message: the prefix byte of the session, followed by the samples as they
arrived. It SHALL NOT convert, collect or split the samples.

#### Scenario: Audio chunk

- **GIVEN** the session 8 is ready with the prefix 1
- **WHEN** the Remote sends `voice_data` for the session 8 with 3200 bytes of samples
- **THEN** Home Assistant gets one binary message of 3201 bytes: the byte 1 and the samples

### Requirement: The end of the audio is a message without samples

For `voice_end` of a session the driver SHALL send Home Assistant a binary message that holds
only the prefix byte of the session. Home Assistant takes it as the end of the audio and goes on
with the pipeline.

#### Scenario: Voice button released

- **GIVEN** the session 8 is ready with the prefix 1
- **WHEN** the Remote sends `voice_end` for the session 8
- **THEN** Home Assistant gets a binary message that holds only the byte 1

### Requirement: Audio without a ready session is dropped

Audio for a session identifier the driver has no run for, or of a run whose `run-start` has not
arrived, SHALL be dropped and not kept for later. The connection of the Remote SHALL stay open.

#### Scenario: Audio before the run has started

- **GIVEN** a Remote started the session 8, and Home Assistant has not sent `run-start` yet
- **WHEN** the Remote sends `voice_data` for the session 8
- **THEN** nothing is sent to Home Assistant, and the Remote stays connected

#### Scenario: Unknown session

- **WHEN** the Remote sends `voice_data` for the session 99, which was never started
- **THEN** nothing is sent to Home Assistant

### Requirement: The recognised text is reported

For the event `stt-end` with an `stt_output`, the driver SHALL send the Remote an
`assistant_event` of the type `stt_response` with `text`: the `stt_output.text` of Home
Assistant.

#### Scenario: Speech recognised

- **WHEN** Home Assistant sends `stt-end` with the text "turn on the kitchen light"
- **THEN** the Remote gets `assistant_event` `stt_response` with that text

### Requirement: The answer of the assistant is reported as a text

For the event `intent-end` whose response has a plain speech text (`response.speech.plain.speech`),
the driver SHALL send the Remote an `assistant_event` of the type `text_response` with that
`text`, and with `success` true when the `response_type` is `action_done` or `query_answer`, and
false otherwise. Without such a text it SHALL send nothing for the event.

#### Scenario: Action done

- **WHEN** Home Assistant sends `intent-end` with the response type `action_done` and the plain speech "Turned on the light"
- **THEN** the Remote gets `assistant_event` `text_response` with `success` true and that text

#### Scenario: Assistant reports an error

- **WHEN** Home Assistant sends `intent-end` with the response type `error` and the plain speech "Sorry, I couldn't understand that"
- **THEN** the Remote gets `assistant_event` `text_response` with `success` false and that text

### Requirement: The spoken answer is reported with an address the Remote can fetch

For the event `tts-end` with a `tts_output`, the driver SHALL send the Remote an
`assistant_event` of the type `speech_response` with its `url` and `mime_type`. A `url` that
starts with `/` SHALL be completed with the address of the Home Assistant server: the scheme
`https` when the driver is connected with `wss` and `http` otherwise, its host and its port.

#### Scenario: Relative address

- **GIVEN** the driver is connected to `ws://ha.example.com:8123/api/websocket`
- **WHEN** Home Assistant sends `tts-end` with the `url` `/api/tts_proxy/abc.mp3` and the `mime_type` `audio/mpeg`
- **THEN** the Remote gets `assistant_event` `speech_response` with the `url` `http://ha.example.com:8123/api/tts_proxy/abc.mp3` and `audio/mpeg`

#### Scenario: Secure connection without a port

- **GIVEN** the driver is connected to `wss://ha.example.com/api/websocket`
- **WHEN** Home Assistant sends `tts-end` with the `url` `/api/tts_proxy/abc.mp3`
- **THEN** the `url` of the event is `https://ha.example.com:443/api/tts_proxy/abc.mp3`

### Requirement: The end of a run finishes the session

For the event `run-end` the driver SHALL send the Remote an `assistant_event` of the type
`finished` with the entity identifier and the session identifier.

#### Scenario: Run ended

- **WHEN** Home Assistant sends `run-end` for the run of the session 8
- **THEN** the Remote gets `assistant_event` `finished` for the session 8

### Requirement: An error of the pipeline is reported with a code of the Integration API

For the event `error` the driver SHALL send the Remote an `assistant_event` `error` with the
message of Home Assistant and a code: `TIMEOUT` for `timeout`; `NO_TEXT_RECOGNIZED` for
`stt-no-text-recognized`; `INVALID_AUDIO` for `stt-provider-unsupported-metadata`;
`INTENT_FAILED` for `intent-failed`; `TTS_FAILED` for `tts-failed`; `SERVICE_UNAVAILABLE` for
`stt-provider-missing`, `intent-not-supported`, `tts-not-supported` and the wake word errors;
`UNEXPECTED_ERROR` for every other code.

#### Scenario: Nothing understood

- **WHEN** Home Assistant sends `error` with the code `stt-no-text-recognized`
- **THEN** the Remote gets `assistant_event` `error` with the code `NO_TEXT_RECOGNIZED` and the message of Home Assistant

#### Scenario: Pipeline timed out

- **WHEN** Home Assistant sends `error` with the code `timeout`
- **THEN** the Remote gets `assistant_event` `error` with the code `TIMEOUT`

#### Scenario: Intent failed

- **WHEN** Home Assistant sends `error` with the code `intent-failed`
- **THEN** the Remote gets `assistant_event` `error` with the code `INTENT_FAILED`

#### Scenario: Unknown code

- **WHEN** Home Assistant sends `error` with a code the driver does not know
- **THEN** the Remote gets `assistant_event` `error` with the code `UNEXPECTED_ERROR`

### Requirement: The other events of a pipeline are not reported

The driver SHALL send the Remote nothing for the events `stt-start`, `stt-vad-start`,
`stt-vad-end`, `intent-start`, `intent-progress`, `tts-start` and the wake word events, for an
`stt-end` without an `stt_output`, a `tts-end` without a `tts_output`, and an event it cannot
read.

#### Scenario: Start of the speech recognition

- **WHEN** Home Assistant sends `stt-start` and then `stt-vad-start` for a run
- **THEN** the Remote gets no `assistant_event` for them

### Requirement: The events of a run are reported for a limited time

The driver SHALL report the events of a run until 10 seconds after its `run-end`, so that an
`error` that follows the `run-end` still reaches the Remote. It SHALL NOT report an event that
arrives later, or more than 180 seconds after the run was started.

#### Scenario: Error after the end

- **WHEN** Home Assistant sends `run-end` and, 2 seconds later, `error` for the same run
- **THEN** the Remote gets `finished` and then `error`

#### Scenario: Late event

- **WHEN** Home Assistant sends an event of a run 15 seconds after its `run-end`
- **THEN** the Remote gets nothing for it
