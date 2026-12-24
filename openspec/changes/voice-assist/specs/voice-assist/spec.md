# voice-assist Specification Delta

## ADDED Requirements

### Requirement: voice_start is answered at once

The driver SHALL answer a valid `voice_start` with success before it asks Home Assistant for the run. A run that Home Assistant refuses, or does not confirm within 5 seconds, SHALL end the session with the event
`error`, the code `SERVICE_UNAVAILABLE` and the message of Home Assistant.

#### Scenario: Unknown profile

- **WHEN** a Remote sends `voice_start` with a `profile_id` Home Assistant does not know
- **THEN** the command is answered with 200, and the Remote gets `assistant_event` `error` with the code `SERVICE_UNAVAILABLE`, and no `ready`

### Requirement: A voice command waits for the connection

When the driver is not connected to Home Assistant, a session SHALL wait up to 5 seconds for a connection. Without one it SHALL end with the event `error` and the code `SERVICE_UNAVAILABLE`.

#### Scenario: Voice button that wakes the Remote

- **GIVEN** a driver that has disconnected for a standby
- **WHEN** the Remote wakes up and sends `voice_start` right away
- **THEN** the Remote gets `ready` once the driver has connected again and Home Assistant has started the run

#### Scenario: Home Assistant is off

- **WHEN** a Remote sends `voice_start` while Home Assistant cannot be reached
- **THEN** the Remote gets `error` with `SERVICE_UNAVAILABLE` after 5 seconds

### Requirement: One session at a time belongs to its Remote

The driver SHALL run one voice session at a time and send its events only to the Remote that started it. `voice_start` of another Remote SHALL be answered with 503 `SERVICE_UNAVAILABLE` meanwhile. A new session of the same Remote SHALL
replace the running one, which ends without an event.

#### Scenario: Two Remotes

- **GIVEN** a session of one Remote runs
- **WHEN** another Remote sends `voice_start`
- **THEN** it gets the answer 503, no event of the running session, and that session goes on

### Requirement: A session that cannot go on ends with an error

When the connection to Home Assistant ends during a session, the driver SHALL end the session with the event `error` and the code `SERVICE_UNAVAILABLE`. When its time limit is reached, the code SHALL be `TIMEOUT`.

#### Scenario: Connection lost while the user speaks

- **GIVEN** a session that is ready
- **WHEN** the connection to Home Assistant is lost
- **THEN** the Remote gets `error` with `SERVICE_UNAVAILABLE`

### Requirement: A session that is given up cancels a run that still listens

When the Remote of a session disconnects or starts another session, or the time limit is reached, the driver SHALL cancel the run in Home Assistant with `unsubscribe_events` if the user can still say something: before `voice_end`, and before Home
Assistant has reported the end of the speech. After that it SHALL let the run go on.

#### Scenario: Remote gone while the user speaks

- **GIVEN** a session that is ready, and no `voice_end` yet
- **WHEN** the Remote disconnects
- **THEN** Home Assistant gets `unsubscribe_events` for the run, and carries out nothing

#### Scenario: Remote gone after the command

- **GIVEN** a session whose Remote has sent `voice_end`
- **WHEN** the Remote disconnects before the answer
- **THEN** the run goes on in Home Assistant, and the command of the user is carried out

### Requirement: Audio in another format than announced ends the session

When `voice_begin` names another audio format than the `voice_start` of its session, the driver SHALL end the session with the event `error` and the code `INVALID_AUDIO`. The connection of the Remote SHALL stay open.

#### Scenario: Other sample rate

- **GIVEN** a session with 16000 Hz
- **WHEN** the Remote sends `voice_begin` with 44100 Hz
- **THEN** it gets `error` with `INVALID_AUDIO`, and stays connected

## MODIFIED Requirements

### Requirement: The entity has a name, an icon and the state ON

The entity `assist` SHALL have a name in each of the 15 languages of the driver, which `driver-setup` names, the icon `uc:microphone`, and in the entity states the attribute `state` with the value `ON`. While Home Assistant cannot be reached, it is unavailable as every other entity.

#### Scenario: Entity of Assist

- **GIVEN** Home Assistant has an Assist pipeline with a speech-to-text engine
- **WHEN** a Remote asks for the available entities and then for the entity states
- **THEN** the entity `assist` has an English name, the icon `uc:microphone` and the state `ON`

### Requirement: Each pipeline is a profile of the entity

The option `profiles` of the entity SHALL hold one profile for each pipeline: `id` is the
identifier of the pipeline, `name` its name and `language` its language. A name of more than 50 characters SHALL be shortened to 50, and an empty one replaced by the identifier. The `features` of a
profile SHALL be `transcription` and `response_text`, and `response_speech` as well when the
pipeline has a text-to-speech engine.

#### Scenario: Two pipelines

- **GIVEN** the pipelines "Home" in `en` with a text-to-speech engine and "Zuhause" in `de` without one
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has two profiles with these names and languages, and only the profile "Home" has the feature `response_speech`

#### Scenario: Long name

- **GIVEN** a pipeline whose name has 60 characters
- **WHEN** a Remote asks for the available entities
- **THEN** the name of its profile has the first 50 of them

### Requirement: Pipelines that cannot be read leave the entity as it was

When Home Assistant answers the request for the pipelines with an error, or not within 3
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

### Requirement: The profile and the timeout of voice_start are passed on

The driver SHALL send the parameter `profile_id` as `pipeline` of `assist_pipeline/run`, and SHALL leave it out when the command does not have it, so that Home Assistant uses its preferred pipeline. It SHALL send the parameter `timeout`, a
whole number of seconds, as `timeout`, and 30 when the command does not have it. The session has the same time limit.

#### Scenario: Chosen profile and timeout

- **WHEN** a Remote sends `voice_start` with `profile_id` `01abc` and `timeout` 20
- **THEN** the run request holds `pipeline` `01abc` and `timeout` 20

#### Scenario: Neither of them

- **WHEN** a Remote sends `voice_start` without `profile_id` and `timeout`
- **THEN** the run request holds no `pipeline`, and `timeout` 30

### Requirement: voice_start is the only command

Another command than `voice_start` for an entity of the type voice assistant SHALL be answered
with the result code 501 `NOT_IMPLEMENTED`.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `voice_end` for the entity `assist`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`

### Requirement: Audio without a ready session is dropped

Audio for a session identifier the driver has no session for SHALL be dropped and not kept for later. The connection of the Remote SHALL stay open. A Remote sends audio only after `ready`; audio
that arrives before the `run-start` SHALL NOT be sent to Home Assistant before it.

#### Scenario: Audio before the run has started

- **GIVEN** a Remote started the session 8, and Home Assistant has not sent `run-start` yet
- **WHEN** the Remote sends `voice_data` for the session 8
- **THEN** nothing is sent to Home Assistant, and the Remote stays connected

#### Scenario: Unknown session

- **WHEN** the Remote sends `voice_data` for the session 99, which was never started
- **THEN** nothing is sent to Home Assistant

### Requirement: The end of a run finishes the session

For the event `run-end` the driver SHALL send the Remote an `assistant_event` of the type
`finished` with the entity identifier and the session identifier. When the run ended without an `intent-end`, it SHALL wait 1 second for an `error` first, and report that instead. After `finished` or `error` it SHALL report nothing more of
the session.

#### Scenario: Run ended

- **WHEN** Home Assistant sends `run-end` for the run of the session 8
- **THEN** the Remote gets `assistant_event` `finished` for the session 8

#### Scenario: Time limit of Home Assistant

- **WHEN** Home Assistant sends `run-end` without an answer before it, and then `error` with the code `timeout`
- **THEN** the Remote gets `error` with the code `TIMEOUT`, and no `finished`

#### Scenario: Failed run

- **WHEN** Home Assistant sends `error` and then `run-end`
- **THEN** the Remote gets `error`, and no `finished`

## REMOVED Requirements

### Requirement: voice_start is answered when Home Assistant has accepted the run

**Reason**: The SDK answers the command before it calls the driver (D-VA-6).
**Migration**: "voice_start is answered at once".

### Requirement: The events of a run are reported for a limited time

**Reason**: A session has a time limit and ends with one event (D-VA-13, D-VA-16).
**Migration**: "The end of a run finishes the session" and "A session that cannot go on ends with an error".
