# Design

## Context

The released driver keeps a table of sessions in the client and handles each event of Home Assistant on its own (`crates/legacy/src/client/assist/`, `crates/legacy/src/client/get_entities.rs:98`). The driver on the SDK has:

- `VoiceSession` of the SDK: a handler that runs for one voice command, reads the audio and reports. When it returns, the SDK sends `finished` or `error`.
- `HaClient::subscribe` for `assist_pipeline/run`, whose events come as `Event::Subscription` with the key of the run; `send_audio`, `unsubscribe` and `forget` (ADR 0005).
- `fake-ha` with Assist pipelines, runs, and their failures.

Checked in Home Assistant 2026.12.3 (`components/assist_pipeline/websocket_api.py`): `unsubscribe_events` for a run cancels it at once, also what it is about to do. A run ends with `run-end`, also after an `error`. Only the time limit reports its `error` after the `run-end`.

## Goals / Non-Goals

**Goals**: the voice assistant with what the living spec says and the agreed dispositions.

**Non-Goals**: a conversation over several commands (D-VA-18); a relay for the spoken answer (D-VA-15); the tool `voice-command`, which M10 moves.

## Decisions

### D1. The entity is part of the entity list

The pipelines are asked for together with the display information, before the states, each time that is read. So they are up to date with each request of a Remote, as today. The entity is then put into the list with the entities of Home
Assistant, with or without the Home Assistant component. The pipelines read last are kept in the series of connections, as the display information is (ADR 0006 item 3), and used when they cannot be read.

The request has a time limit of 3 seconds, like the display information. The states are read after both, and a Remote gets its answer after 5 seconds in any case. VA-6.

- Alternative: ask for them once per connection. Rejected: a new pipeline would be missing until the next connection.

### D2. A session is one function

`crates/intg-hass/src/voice/`, the handler of the entity:

1. Wait until there is a connection, at most 5 seconds (VA-4).
2. Start the run and wait for its result and its `run-start`. Then tell the Remote `ready`.
3. Pass on each chunk of audio as it is, and the end of the audio as a message without samples. At the same time read the events and report them.
4. Return at the end of the run.

What an event means is a function without I/O, so that it can be tested by itself: event in; report, error, end or nothing out.

### D3. The events of a run find their session

The connection gives each `Event::Subscription` to a table of the runs, by its key. Each run has a queue of 64 events. When the connection ends, the table is cleared, which ends the sessions with `SERVICE_UNAVAILABLE` (D-VA-13). A run
whose queue is full is given up with an error in the log: a run has about 15 events, but `intent-progress` comes for each piece of an answer, so these are left out before the queue.

### D4. How a session ends

- **`run-end`**: the session is finished. If there was no answer before (`intent-end`), the driver waits 1 second for an `error`, since that is how Home Assistant reports its time limit.
- **`error`**: the session ends with it. The `run-end` that follows is not reported any more: an `error` ends the session on the Remote, and no `finished` follows it. VA-3.
- **The Remote is gone, starts another session, or the time limit of the session is reached**: the SDK gives up the handler. As long as Home Assistant listens, the run is cancelled with `unsubscribe_events`: nobody will say the rest. Once the
  audio has ended, or Home Assistant has reported the end of the speech (`stt-vad-end`, `stt-end`), the run goes on without the driver: the user has given a command, and Home Assistant carries it out as today. VA-2.

- Alternative for the first case: end the audio. Rejected: Home Assistant would carry out half a sentence.

### D5. The time limit

The SDK ends a session after the `timeout` of `voice_start`, or after 30 seconds without one, and gives this value to the driver, which passes it on as today. VA-1.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Sessions | One | Another Remote gets 503; the same Remote replaces its session (SDK) |
| Audio that waits for the driver | 64 chunks (SDK) | The session ends with an error |
| Audio towards Home Assistant | The queue of the client (ADR 0005) | The session ends with an error |
| Events that wait for a session | 64 | The session ends with an error |
| The wait for a connection, for the result of the run | 5 seconds each | `SERVICE_UNAVAILABLE` |
| A session | `timeout` of the command, or 30 seconds | `TIMEOUT` |

## Failure Mode Analysis

- [Home Assistant has no Assist] → The request is answered with an error at once; there is no entity.
- [The pipelines are gone or changed] → The entity is removed or changed with the next reading. A command with a profile that is gone ends with `SERVICE_UNAVAILABLE` and the message of Home Assistant.
- [The connection is lost while the user speaks] → The session ends with `SERVICE_UNAVAILABLE`. Home Assistant ends the run with the connection.
- [A standby during a session] → The driver disconnects, with the same result.
- [The user releases the button without a word] → Home Assistant reports `stt-no-text-recognized`, as today.
- [An event that cannot be read] → It is logged and left out, as today. A `run-start` without a number for the audio ends the session with an error.
- [Two pipelines with one identifier, or a name the SDK refuses] → A name is shortened to 50 characters, and an empty one replaced by the identifier (VA-5).

## Migration Plan

Nothing is released by itself. Rollback is a revert.

Verification: unit tests for the pipelines and the events; tests with the simulated Remote and `fake-ha` for whole sessions, each error, an abort in each phase and a lost connection; the entity of both drivers with a real server, read only; a
recorded command with a real server, by the maintainers.

## Results

Checked on 2026-12-24:

- **The entity of both drivers** with a real server that has three pipelines, read only: the same options, features, icon and state. The available entities have no attributes, as those of every other entity (`entity-catalog`).
- **The name** has the languages of the released driver, such as `de`, and the variants of the catalogs, such as `de_CH`.
- **Whole sessions** with the simulated Remote and `fake-ha`. No voice command was sent to a real server: that is left to the device checks.
- **Audio before `run-start`** is kept by the SDK and passed on after it. A Remote sends none before `ready`.

## Open Questions

None.

Answered by the maintainers on 2026-12-24:

- **VA-1, a `voice_start` without `timeout`**: 30 seconds, by the SDK (D5). Today Home Assistant ends the run after 300 seconds.
- **VA-2, a session that is given up**: the run is cancelled while the user speaks, and goes on after that (D4). Today it always goes on.
- **VA-4, a voice command while the driver connects**: it waits up to 5 seconds for the connection (D2). Today it is answered with 503.
- **VA-3, the end of a run that failed**: only `error`, as the SDK does it. The Remote ends the session with either event, so the `finished` that the released driver sends after it has no use. The documentation of the API and of the SDK is made clear about it.
- **VA-5, a pipeline with an empty name**, which Home Assistant allows and the Integration API does not (1 to 50 characters): its identifier is the name.
- **VA-6, the time limit for reading the pipelines**: 3 seconds, together with EV-4. With 5 seconds, as in the released driver, a server that does not answer this request makes the first request for the entities fail with 503.
