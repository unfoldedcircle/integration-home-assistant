# Tasks

Group 0 comes first. Groups 1 and 2 change different files and run in parallel. Group 3 needs both. Groups 4
and 5 need group 3, change different files and run in parallel. Group 6 is last. The groups 1 to 5 are the steps
M3.1 to M3.5 of the migration.

At the end of every group these pass: `cargo fmt --all -- --check`,
`cargo clippy --locked --workspace --all-targets --features uc-intg-hass/mdns-sd,uc-intg-hass/audio -- -D warnings`,
`cargo test --locked --workspace --features uc-intg-hass/mdns-sd`, `tools/check-headers.sh`.
`crates/legacy` is not changed by any task.

## 0. Decisions and the empty crate

- [x] 0.1 The open questions HC-1 to HC-9 of `design.md` are decided, and `proposal.md`, `design.md`, the delta, ADR 0005 and these tasks say what was decided.
- [x] 0.2 Re-verify every `file:line` of `design.md` against the sources it names; verify by a list of the references that moved, fixed in `design.md`.
- [x] 0.3 Add `crates/ha-client` to the workspace with the dependencies of the proposal (design D1, D2), empty modules `core::protocol`, `core::link`, `core::component`, and the git source of `ucr-ws-client` in `deny.toml`; verify that `Cargo.lock` gets `ucr-ws-client` 0.4.0 and the crate only, no other version, and that `cargo deny --locked check licenses sources bans` passes.

## 1. Protocol core (M3.1)

Files: `crates/ha-client/src/core/protocol.rs` and modules below it.

- [x] 1.1 The messages: reading a text into the kinds of design D4, writing `auth` and requests; unit tests with every row of "A connection ends" and "does not end it" of design D7 that is about a message, also a `result` without `success`, a number as `id` that is no `u32`, and a text of 5 MiB that is one list of states.
- [x] 1.2 Identifiers, requests and their time limits (design D5); unit tests with a given clock: the first identifier is 1, a result resolves its request and no other, a time limit resolves with `Timeout` and a late result is ignored, the 65th waiting request is `Busy`, `end()` resolves all, the counter at `u32::MAX`.
- [x] 1.3 Subscriptions (design D6); unit tests: the key of `Started`, `Refused` and each event, events before and after `forget` and `unsubscribe`, an event for an unknown `id`, the 17th subscription, a failed subscription.
- [x] 1.4 Property test without a new dependency: any order of calls gives texts whose `id` rises by one; verify by a loop over seeded orders in a unit test.
- [x] 1.5 The queue of messages to send (design D5, HC-9); unit tests with a given clock: one message at a time and in order, a service call dropped after 5 seconds and not before, a request and a subscription that wait longer are kept, the 257th message is `Busy`, the identifiers after a dropped call still rise, and what waits is handed over before the close.

## 2. The life of a connection (M3.2)

Files: `crates/ha-client/src/core/link.rs` and modules below it.

- [x] 2.1 Phases and the reason of the end (design D3, D7); unit tests for every row of the two tables, for a close requested in each phase, and that `End` is returned once.
- [x] 2.2 The heartbeat with ping messages (design D7); unit tests with a given clock for the two scenarios of `connection-lifecycle`, a timeout of 0, an interval of 0, a ping that cannot be queued, no ping at a tick before the authentication but the end after the timeout, and a clock that stands still for an hour and then goes on, as after a suspend.
- [x] 2.3 The missed pongs for ping frames from interval and timeout (design D2); unit tests with 20 and 40 seconds, a timeout below the interval, and a timeout of 0.

## 3. The machine and the Tokio layer (M3.3)

Files: `crates/ha-client/src/core/mod.rs`, `src/config.rs`, `src/error.rs`, `src/client.rs`, `src/lib.rs`, `tests/connection.rs`, `tests/core_has_no_io.rs`; `crates/fake-ha/src/` for the listener with TLS.

- [x] 3.1 `core::Machine` joins the two halves (design D4); unit tests run a whole connection without the component from the opening to `Ready` and to each reason of the end, as texts in and out.
- [x] 3.2 The settings of a connection and their mapping to the transport (design D2); unit tests for each row, and for settings the transport refuses, which fail `connect` without an attempt.
- [x] 3.3 The task, the handle and the event channel (design D9, D10); tests against `fake-ha`: a connection to `Ready`, requests from 20 tasks at once without an `id_reuse`, a request that times out and one that waits when the connection is dropped, a full event channel that loses no event, a server that does not read, after which service calls older than 5 seconds do not arrive and the connection is still there, a `request` awaited by the reader of the events while the channel is full, which ends with its time limit, a `request` directly after `Authenticated` and one before it, `close()` while connecting, connected and after the end, and that no task is left after the last handle is dropped.
- [x] 3.4 The failure modes of design "Risks" that need a server: refused, a wrong path, a silent server after the opening, a rejected token, a changed token on the next client, a close with a code, a dropped connection, a text that is no JSON, a binary message, a message above the size limit, a silent server with ping frames; one test each, with the reason of the end and what `fake-ha` recorded.
- [x] 3.5 `fake-ha` with TLS (design D12, HC-6) and the certificate check: a self-signed certificate ends as `Unreachable(Tls)`, and connects with `accept_invalid_certs`.
- [x] 3.6 Logging (design D11); a test logs at trace with both tracing switches and finds no token, and the type of the `auth` message.
- [x] 3.7 `tests/core_has_no_io.rs` (design D1, D10) and the rustdoc of the crate with the table of bounds; verify that the test fails with a `use tokio` added to `core/`, and `cargo doc -p ha-client` without warnings.

## 4. The component (M3.4)

Files: `crates/ha-client/src/core/component.rs`, its use in `core/mod.rs` and `client.rs`, `tests/component.rs`; `crates/fake-ha/src/component.rs` and `entities.rs` for `component_loaded`.

- [x] 4.1 The messages of the component and the source of state changes (design D8); unit tests for every requirement of `home-assistant-connection` on the component, as texts in and out, also the three tests of today named in design D12 against `fake-ha`.
- [x] 4.2 The repeats of the component request (design D8, the delta); unit tests with a given clock: 8 requests in an hour without the component, none after it is found, a repeat at the event for `unfoldedcircle` and none for another component, the unsubscriptions when it is found, a refused `component_loaded` subscription.
- [x] 4.3 `fake-ha`: `load_component` and the event to its subscriptions; tests in `crates/fake-ha/tests/messages/` for the form of the event and for commands that appear without it.
- [x] 4.4 `get_states` with and without the component, with the component request before it; tests against `fake-ha` for the order of identifiers when the component appears, a refused states request, `ComponentFound`, and that changes sent before and after the states are read in that order.

## 5. The connection tests of today (M3.5)

Files: `crates/ha-client/tests/legacy_connection.rs`, `tests/voice_subscription.rs`.

- [x] 5.1 Carry over the tests of today that design D12 marks "here", except the three of task 4.1, with the name of the test of today in a comment; verify that each row of the table has its test or names M5.
- [x] 5.2 A voice run of `fake-ha` over `subscribe` and `send_audio` (design D6): the speech ended by Home Assistant while audio is still sent, the audio ended by the client, `error` after `run-end` at a time limit, a refused run, `unsubscribe` and `forget`.

## 6. Checks and documents

- [x] 6.1 Check against a real Home Assistant, reading only: `subscribe_events` for `component_loaded` is confirmed, and `unsubscribe_events` for it (done with the token of an administrator; for other users the source is the proof); record the version of Home Assistant and the result in `design.md`. No name or value of the installation in the repository.
- [x] 6.2 Record in `design.md` every difference between the simulation, the living specs and the client that came up, and how it was resolved.
- [x] 6.3 Name the crate in `CONTRIBUTING.md` and update section 11 of `docs/sdk-migration/PLAN.md`; verify the links.
- [x] 6.4 `CHANGELOG.md`: no entry with this change, since no release uses the crate; the entry for the component check is made by the change that puts the client into the driver (M5). Verify that `## Unreleased` is unchanged.

Device checks: none. No driver uses the crate before M5; the check for the component on a Remote with the
component installed belongs to M5 and M6.

## Workflow follow-up

- Archive the change in a pull request of its own after the implementation has merged.
