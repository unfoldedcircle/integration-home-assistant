# Proposal

## Why

The Home Assistant side of the driver is an Actix actor that holds the connection, the protocol and the
conversion of entities in one type, and it can only be tested through the controller of the driver. The
driver on the SDK needs it without Actix ([ADR 0002](../../../docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md),
item 3). This change (M3 of the [migration plan](../../../docs/sdk-migration/PLAN.md)) builds the
connection and the protocol as a crate of its own, tested against the simulated Home Assistant of M2. It
also replaces the check for the Unfolded Circle component, which asks Home Assistant every 5 seconds
without an end today (disposition D-HA-3).

## What Changes

- **A new crate `crates/ha-client`**: the Home Assistant WebSocket client on Tokio, without a dependency
  on the SDK or on the model of the Integration API. Nothing uses it in a release before M5.
- **A protocol core without I/O**: the authentication, the identifiers of requests, requests with their
  answers and time limits, subscriptions, the messages and the check of the component, the heartbeat and
  the life of a connection. It takes what happened and the current time and returns what to do.
- **A thin Tokio layer** on the Tokio client of `ucr-ws-client` 0.4.0: one task for a connection, a
  handle to ask it, and its events on one bounded channel.
- **One connection for a client.** It ends with a reason that says whether to try again; the crate does
  not reconnect. Who does is the owner: in the driver the SDK, with the reconnect settings (D-CL-7, M5).
- **A better check for the component** (D-HA-3): the request `unfoldedcircle/info` is repeated when Home
  Assistant reports that the component is loaded, before each request for states as today, and a few
  times with a growing delay that ends (decision HC-2).
- **No `ping` message before the authentication** (HC-3): Home Assistant can take it for a failed
  authentication, and the driver would stop with a good token.
- **A command does not wait without an end** (HC-8, HC-9): the queue of messages to send has a limit, and a
  service call that waited in it for 5 seconds is dropped. What the operating system has taken for sending is
  not covered, as today.
- **`fake-ha` learns two things** for the tests: the event `component_loaded`, and a listener with TLS.
- **The connection tests of today** are carried over to the new client, as far as they are about one
  connection. Those about retrying, standby and the device state go to M5 (table in `design.md`).

Not in this change: the conversion of entities and commands (M6, M7), the typed messages for the display
of sensors (M7b), media (M7d) and voice (M9), which are added on the request and subscription of this
change; when the driver connects and retries (M5); the settings and the environment (M4, M10).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `home-assistant-connection`: how often the driver asks for the Home Assistant component while it is not
  found (D-HA-3), and the event subscription it uses for that; no `ping` before the authentication; a service call that waited too long is dropped.

## Impact

**Integration API.** Not touched. No message, no version.

**Home Assistant WebSocket API.** Added: `subscribe_events` with the `event_type` `component_loaded`, and
`unsubscribe_events` for it, on a connection without the component. Changed: when `unfoldedcircle/info`
is repeated. Every other message keeps its form and its order.

**Stored data and upgrades.** None. The crate reads no file and no environment variable: its owner gives
it the address, the access token and the connection settings. Entity identifiers and `driver.json` are
not touched.

**The driver of today.** `crates/legacy` is not changed. It keeps asking every 5 seconds until the
cutover.

**Dependencies** (approved, HC-5). One package is new in `Cargo.lock`; every other one is there
today in the same version, through the SDK or the driver of today:

| Crate | Version | Licence | New in the lock | Why |
|---|---|---|---|---|
| `ucr-ws-client` | 0.4.0, git tag `v0.4.0` | MIT OR Apache-2.0 | yes | The WebSocket transport; feature `rustls-platform-verifier` only, as the driver of today |
| `tokio` | 1 | MIT | no | Task, channels, timers |
| `serde`, `serde_json` | 1 | MIT OR Apache-2.0 | no | The messages |
| `bytes` | 1 | MIT | no | Binary messages, the type of the transport |
| `thiserror` | 2 | MIT OR Apache-2.0 | no | Error types, as in integration-androidtv |
| `time` | 0.3.55 | MIT OR Apache-2.0 | no | The time of an event of Home Assistant |
| `tracing` | 0.1 | MIT | no | Logging |

`ucr-ws-client` brings `tokio-tungstenite` 0.30, `rustls` 0.23, `rustls-platform-verifier` 0.7.1,
`futures` 0.3, `derive_builder` 0.20.2, `fastrand` 2 and `log` 0.4 with it; none is new in the lock.
For tests only, in `fake-ha` (approved, HC-6): `rcgen` 0.14 (MIT OR Apache-2.0) with `pem` 4 (MIT)
and `yasna` 0.6 (MIT OR Apache-2.0), all three new in the lock, and `tokio-rustls` 0.26
(MIT OR Apache-2.0), which is there.
