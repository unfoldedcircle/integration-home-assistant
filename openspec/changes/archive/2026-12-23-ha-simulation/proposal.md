# Proposal

## Why

Everything that comes after this change in the [migration plan](../../../docs/sdk-migration/PLAN.md) talks
to Home Assistant: the client (M3), the connection (M5), the entities (M6, M7), media (M8) and voice (M9).
The simulated Home Assistant the tests have today only gets a client connected: it has no entities, sends
no events, and knows neither media nor voice. This change (M2) makes it a crate of its own that answers
as Home Assistant and its Unfolded Circle component do, so that each later change can be tested without a
server, and the driver of today and the new one can be compared on the same input.

## What Changes

- **A new crate `crates/fake-ha`**, for tests only: a Home Assistant WebSocket server on the loopback
  interface that a test configures and observes. It answers every message the driver of today sends, with
  and without the component, and sends the events that follow.
- **Faults on request**: a refused connection, a rejected token, a lost connection, an answer that fails,
  comes late or never, and messages a client cannot read.
- **A record of what the client sent**, which a test waits on instead of sleeping.
- **A test with the driver of today**: it runs in the test, between the simulated Remote of the SDK and
  the new crate. This shows that the simulation is good enough for the driver that works with a real Home
  Assistant, before a new client is written against it.

Not in this change: a server with TLS (M3, with the tests of the certificate check), the comparison of the
two drivers (from M5 on, when the new one has something to compare), and any change of the driver.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The change adds test tooling and changes nothing a user, a Remote or Home Assistant can observe; it
sets `skip_specs`.

## Impact

**Integration API.** Not touched.

**Home Assistant WebSocket API.** No message of the driver is added or changed. The simulation follows
Home Assistant 2026.12.3 and the component hass-unfoldedcircle 2.3.6. Their messages are described in
`design.md`; no code of either project is taken over.

**Stored data and upgrades.** None. Nothing of this change is in a release.

**Dependencies** of the test crate. All of them are in `Cargo.lock` today, in the same version:

| Crate | Licence | Why |
|---|---|---|
| `tokio` | MIT | Runtime |
| `tokio-tungstenite` | MIT | The WebSocket server, as in the connection tests of today |
| `futures-util` | MIT OR Apache-2.0 | Its streams |
| `serde_json` | MIT OR Apache-2.0 | The messages |
| `time` | MIT OR Apache-2.0 | The timestamps of Home Assistant, as in Android TV. Not `chrono`, which `uc_api` uses: it is unmaintained (RUSTSEC-2026-0543) |
| `ucr-integration-testing`, `uc-intg-hass` (the driver of today), `actix`, `actix-web`, for its own tests only | MIT OR Apache-2.0; MPL-2.0; MIT OR Apache-2.0 | The test with the driver of today. They go with the cutover |
