# Design

## Context

Current State Analysis against `sdk-migration` at `9c55c33`.

- **The simulation of today** is a part of `crates/legacy/tests/ha_connection.rs:28-241`: a server on
  `tokio-tungstenite`, switches for faults, and a log of strings such as `msg:get_states`. `get_states` is
  always answered with an empty list. It sends no state change, and rejects media, voice, the entity
  registry and service calls as unknown. The messages of the component get `{"state": "ok"}`, its states an empty list.
- **It is only used from Actix**: the tests drive the controller of the driver with actor messages
  (`tests/ha_connection.rs:243-358`), not over a WebSocket as a Remote does.
- **The driver of today sends 19 kinds of messages** and binary audio (table in D3).
- **Voice has no test** apart from the mapping of the error codes, and media browsing is tested only from the
  conversion of an answer on.

What this change replaces: nothing. The tests of today stay as they are, since `crates/legacy` is not
changed (AGENTS.md). M3 carries them over to the new client.

Tried in a throwaway copy on 2026-12-23:

| Tried | Result |
|---|---|
| The driver of today as a library in a test, on a thread with its Actix runtime, on a free port; the SDK's `TestRemote` as the Remote; a stand-in of 30 lines for Home Assistant | Works: the Remote gets `CONNECTED` and one available entity, in 0.1 s |
| `Cargo.lock` with the new crate | No new package apart from the crate itself, no changed version |
| `cargo deny check`; the list of third-party licences | Passes; unchanged |

Sources of the behaviour below, read on 2026-12-23: Home Assistant 2026.12.3 (`websocket_api`,
`assist_pipeline`, `media_player`, `media_source`, `config/entity_registry`, `frontend`) and
hass-unfoldedcircle 2.3.6 (`websocket.py`, `helpers.py`).

## Goals / Non-Goals

**Goals:**

- A test says what Home Assistant has and does in a few lines, and sees what the client sent.
- The answers have the form and the order of Home Assistant, also where the driver does not look today: a
  client that relies on a wrong simulation fails at the user.
- The same simulation serves the client, the new driver and the driver of today.

**Non-Goals:**

- A complete Home Assistant: no users and permissions, no areas, no other messages than those of D3.
- Effects of a service call. A test sets the state that follows; which one it is differs by integration.
- TLS. The tests of the certificate check need it with M3, and then a way to make a certificate.
- The rules by which the driver of today converts entities. They are tested with its unit tests.

## Decisions

### D1. A library crate for tests

`crates/fake-ha`, `publish = false`, with the lints of the workspace. Other crates take it as a
development dependency, so nothing of it can get into a release.

- Alternative: a program that tests start. Rejected: a test could not change a state or wait for a message
  without a protocol of its own.
- Alternative: a real Home Assistant in a container. Rejected for these tests: slow, and it cannot be told to
  fail. The check against a real server stays a step of its own (task 7.1).

### D2. The test holds a handle

`FakeHa::start()` listens on a free port of `127.0.0.1` and returns a handle; dropping it ends the server and
its connections. The methods, by what they are for:

| Area | Methods (names may change in the implementation) |
|---|---|
| Start | `builder()`: the token, the component, the version of Home Assistant; `url()` |
| Entities | `set_state(id, state, attributes)`, `remove_state(id)`: the state and the event to each subscription |
| Component | `set_component(true)`, also on an open connection; `choose_entities(client_id, ids)`: what a user does in Home Assistant |
| Sensors | the entries of the entity registry; the texts of `frontend/get_translations` by language and category |
| Media | a tree of items for each media player and for the media sources; the results of a search |
| Voice | the pipelines, the preferred one, and what a run hears and says |
| Faults | D4 |
| Observing | D5 |

The answers are built from `serde_json::Value`. The crate does not take types from the client: a mistake in a
shared type would be on both sides and stay unseen.

### D3. Answers as Home Assistant gives them

| Message | Answer and events |
|---|---|
| Connection | On the path `/api/websocket`, else status 404. `auth_required` with `ha_version` at once. A first message that is not a correct `auth`: `auth_invalid`, or the end of the connection if it is not JSON |
| `auth` | `auth_ok`, or `auth_invalid` with the message "Invalid access token or password" and the end of the connection. Another member, such as an `id`, is refused as well |
| Every message | An `id` not above the last one: error `id_reuse`. An unknown type: error `unknown_command`, and the `id` does not count as used. A message without a usable `id` or `type`: error `invalid_format` |
| `ping` | `pong` |
| `subscribe_events` with `state_changed` | Result `null`; then an event for each change with `event_type`, `data` (`entity_id`, `old_state`, `new_state`), `origin`, `time_fired`, `context`. A removed entity has the `new_state` `null` |
| `unsubscribe_events` | Result `null`, or `not_found`. It also ends an open voice run: `run-end` follows |
| `get_states` | Every entity with `entity_id`, `state`, `attributes`, `last_changed`, `last_reported`, `last_updated`, `context` |
| `call_service` | Result with `context`; an unknown service, set by the test: `not_found` with the members of a translation |
| `config/entity_registry/list_for_display` | `entity_categories` and `entities`, each with `ei`, `lb`, `pl` and, where set, `dp` and `tk` |
| `frontend/get_translations` | `resources` of the language, the category and the integrations asked for |
| `unfoldedcircle/info` | Without the component: unknown. With it: `state` `CONNECTED`, `cat` `DEVICE`, `version` `1.0.0` |
| `unfoldedcircle/event/entities/subscribe` | Result `null`; the listed entities are added to those chosen for the Remote, as below. Then at once one event with the `old_state` `null` for each media player in the list. Later an event for each change of a listed entity, with `data` only: **no `time_fired`** |
| `unfoldedcircle/event/configure/subscribe` | Result `null`; an event with a list of states in `data` when a user chooses entities, not before |
| `unfoldedcircle/event/entities/unsubscribe`, `…/configure/unsubscribe` | Result `null`, also for an unknown subscription |
| `unfoldedcircle/entities/states` | An empty list of identifiers: every entity. Else the listed ones and those chosen for this `client_id`; the listed ones are added to the chosen ones, if Home Assistant knows the Remote. Unknown entities are left out |
| `media_player/browse_media`, `media_player/search_media` | The item with one level of `children`, or `result` with a list; `entity_not_found`, `not_supported`; `invalid_format` if only one of content id and type is given |
| `media_source/search_media` | `result` with a list, or `search_media_failed`, also for a search in all sources at once |
| `assist_pipeline/pipeline/list` | `pipelines` and `preferred_pipeline` |
| `assist_pipeline/run` | `pipeline-not-found`; `validation-error` if the pipeline has no speech recognition, or no speech for a run to `tts`; or the result `null` and then the events of D6. Only runs that start with the stage `stt`, as those of the driver |
| Binary message | Audio for the run with this handler; ignored for an unknown handler; an empty one ends the connection |

Two corrections of the simulation of today: its answers of the component are not those of the component, and
the version and the message of a rejected token differ.

The component's own changes to media players (the position moved on to now, the artist of an episode, resized
pictures) are not simulated. A test that needs them sets the attributes.

### D4. Faults

- **Connection**: refuse new ones; drop without a close frame; close with a code, as at a restart of Home
  Assistant; keep the connection open and stay silent, as a server that is gone.
- **Token**: reject it from now on.
- **One kind of message**: once or always, an error with a code and a text, a result of the test's choice, or
  an answer that is **held** until the test releases it.
- **Raw data to the client**: a text that is not JSON, a binary message, a message in several frames of a
  given size, a result or an event nobody asked for.

A held answer replaces a delay in milliseconds: the test decides when it comes, and no test depends on the
speed of the computer.

### D5. What the client sent

The record holds, in order and for each connection: opened, authenticated or rejected, each message as JSON,
the size and first byte of each binary message, and how the connection ended, with the close code. The token
is left out of the record, also a test token, so that no test prints one by habit.

`expect(…)` waits for the next record that matches and returns it, for at most 5 seconds, and names what did
come if it fails. A test that asserts that something does **not** happen sends a message after it and checks
the record up to there, instead of sleeping.

### D6. A voice run

After the result, `run-start` with `pipeline`, `language`, `conversation_id`, `runner_data`
(`stt_binary_handler_id`, `timeout`) and, for a run to `tts`, `tts_output` with the address of the speech; then
`stt-start`, and `stt-vad-start` with the first audio (Home Assistant: after 0.3 s of speech). The speech ends in
one of two ways:

- Home Assistant hears the silence: `stt-vad-end`, and the run goes on while the client still sends audio, which
  is ignored. This is the normal case. The test says when.
- The client ends the audio with the empty message before that. There is **no `stt-vad-end`**.

Then `stt-end`, `intent-start`, `intent-progress`, `intent-end`, `tts-start` and `tts-end`, up to the stage the
client asked for. An empty answer is not spoken. `run-end` is last.

The test sets the recognised text, the answer and its type, the address of the speech, and a failure of the
recognition of the speech or of the intent: `error` with a code comes in the place of the rest, followed by
`run-end`. An empty recognised text is the error `stt-no-text-recognized`. A speech output that does not work has no
event: Home Assistant refuses the request with `tts-not-supported`. At a timeout Home Assistant sends `run-end` and
then `error` with the code `timeout`; the test can ask for that too. The handler numbers start at 1 on each
connection and count up; the audio is recorded.

A `conversation_id` of the client is kept, unless it has the form of Home Assistant's own identifiers and is not
known.

### D7. Time

The crate starts no timer of its own except for the limit of `expect`. Timestamps are the clock of the
computer plus an offset the test sets, since the driver works out the difference between the clocks.

A connection is served over any byte stream; the listener is one source of them. Tests with paused Tokio time
need this: with a real socket, Tokio moves the paused clock on while a client waits for an answer, and its
timeouts fire at random. Whether the client of M3 uses it is decided there.

### D8. The test with the driver of today

`crates/fake-ha/tests/legacy_driver.rs` starts the driver of today as a library, as its `main.rs` does, on a
thread of its own, with `TestRemote` as the Remote. It covers what the driver does with Home Assistant
(tasks 6.x), not every conversion.

The simulation is right if this driver, which is used with real servers, behaves with it as its living specs
say. A difference is looked up in the source of Home Assistant, and the simulation is changed, not the
driver.

- Alternative: move the 19 connection tests of today to the new crate. Rejected: they would change
  `crates/legacy`, and M3 needs them for the new client anyway.

## What the SDK does not provide

Nothing is missing: `TestRemote` connects on `/ws`, the only path the driver of today accepts.

## Bounds

- Listens on `127.0.0.1` only.
- The record and the messages waiting for a client have no limit: they live as long as one test. Home
  Assistant ends a connection with 4096 waiting messages; this is not simulated.
- `expect`: 5 seconds, in Tokio time.
- Two tests wait for something that must not happen, and can only miss a mistake on a slow computer: a silent
  server sends nothing (100 ms), and the driver of today does not try a rejected token again (400 ms).
- Messages: the limits of `tokio-tungstenite` (64 MiB, 16 MiB for a frame).

## Results

**The driver of today (6.6).** It behaves with the simulation as its living specs say; the simulation did not
have to be changed for it. One thing `legacy_driver.rs` shows is not in the specs: without the component, the Remote also
gets the changes of entities it did not subscribe to. This is D-EC-11, decided with the baseline: the specs
state only that a subscribed Remote gets the change, and the SDK sends it to no other.

**A real server (7.1).** Compared on 2026-12-23 with Home Assistant 2026.12.2, reading only: the names and types
of the members of the connection, `ping`, `get_states`, the display list, the translations, the pipelines,
`subscribe_events`, `unsubscribe_events` and the top level of the media players, and the errors for an unknown
message, an unknown member, an unknown subscription, an unknown pipeline and an unknown player. All members of
the simulation are there with the same types, and the errors have the same codes. Differences:

- The display list has the member `lb`, the labels, for every entity: added to the simulation, as an empty list.
- It has more members for some entities (`ai`, `di`, `ec`, `en`, `hb`, `ic`, `np`). The driver does not read
  them: left out.

The comparison was made before the review below, which did not change the form of these answers.

Not compared: the component, which is not installed there, a state change, a service call, a search and a voice
run. They come from the sources only.

**Review.** An independent review compared the crate with the sources again and found mistakes of the first
version, all corrected with tests: the end of the speech (D6), the end of a run with its subscription, members
missing in three voice events, an authentication and media requests that were checked too loosely, and a server
that did not read while it was writing.

**Not simulated**, and not used by the driver of today:

- The WebSocket ping of Home Assistant every 55 s, and the end of a connection without an authentication within
  10 s. A test drops or closes the connection itself.
- Runs that do not start with the stage `stt`, services with a response, and the filters by domain of the
  display list: refused with `invalid_format`.
- A speech recognition with its own detection of the silence, which sends no `stt-vad-start`; the event
  `intent-progress` with `tts_start_streaming` in a long answer.
- After an unsubscription with a message of the component, `unsubscribe_events` for the same subscription still
  succeeds in Home Assistant; here it is `not_found`.
- The texts of `invalid_format` name the member, but not in the exact words of Home Assistant.

## Risks / Trade-offs

- [The simulation differs from Home Assistant, and the new driver is built on the mistake] → The table of D3
  comes from the sources; the driver of today runs against it (D8); task 7.1 compares the form of the answers
  with a real server.
- [The component is not installed on the server used for 7.1] → Its answers are checked against its source
  only. A preview on a Remote with the component is the first real test (M6).
- [Home Assistant or the component change later] → The versions are named in the crate's documentation. A
  report from a user is reproduced in the simulation first.
- [The simulation grows into a second Home Assistant] → D3 is the list; a further message needs a change that
  uses it.

No Failure Mode Analysis: the change does not touch the driver.

## Migration Plan

Nothing is released. The crate stays after the cutover; the test of D8 and its dependencies go with
`crates/legacy`.

**Verification target:** the crate's own tests with a plain WebSocket client, the test with the driver of today,
and the comparison with a real Home Assistant (7.1). No device check.

## Open Questions

None.
