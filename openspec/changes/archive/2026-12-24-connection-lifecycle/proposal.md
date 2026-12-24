# Proposal

## Why

The driver on the SDK has a client for Home Assistant (M3) and its settings (M4), and nothing that uses them. This change
(M5 of the [migration plan](../../../docs/sdk-migration/PLAN.md)) connects the two: it decides when the driver is connected
to Home Assistant and what a Remote sees of it. The released driver has its own rules for this, tied to the device state.
The maintainers decided to take the rules of the SDK instead (dispositions D-CL-1, D-CL-4, D-CL-8, ADR 0003 item 4).

## What Changes

- **Home Assistant is a hub of the SDK**, and the supervisor of the SDK keeps it connected
  ([ADR 0006](../../../docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md)).
- **Connected while a Remote is awake** (D-CL-4): from the moment a Remote connects, also without a connect request, until the
  last one enters standby, asks to disconnect or is gone. `disconnect_in_standby` has no effect any more (ADR 0003).
- **The device state is the one of the driver** (D-CL-1 to D-CL-3): always `CONNECTED`. While Home Assistant cannot be reached,
  its entities are unavailable instead.
- **The driver tries again without a limit** (D-CL-8), with the reconnect delays of the settings (D-CL-7).
- **A command that arrives while the driver connects waits** for up to 1.5 seconds (D-CL-9); today it is refused.
- **Requests for entities before any were loaded are answered with 503 and a code for the reason** (ADR 0003 item 9), also
  while the driver needs a setup (D-DS-11).
- **Kept as they are:** a rejected token is tried once and then only when a Remote asks; retries keep the address and the
  token of their start (D-CL-12); the limits of time and size; the heartbeat; the close codes; `UC_DISABLE_CERT_VERIFICATION`
  and `UC_HASS_MSG_TRACING`.
- **The log says how the first attempt went**: each failed attempt has its number and the time since the first one, for the open
  question EM-13 (how often the first attempt after a wake-up fails).

Not in this change: the entities, the name of the Remote and its subscribed entities for the Home Assistant component (M6),
new settings by a setup, and the requirement that a setup disconnects and reports the device state `DISCONNECTED` (M8). Until M6 a Remote gets no entities, so this change alone is no version to install.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `connection-lifecycle`: when the driver connects, disconnects and tries again, and what a Remote sees.
- `entity-catalog`: the answer to requests for entities before any were loaded.
- `driver-setup`: what a driver that needs a setup answers, and when it connects.
- `driver-configuration`: a stored limit of attempts has no effect.

## Impact

**Integration API.** The same messages. `device_state` is always `CONNECTED`; `entity_change` with the state `UNAVAILABLE` tells
that Home Assistant cannot be reached; `msg_data.code` of an error names the reason (`DEVICE_UNREACHABLE`,
`DEVICE_UNAUTHORIZED`, `ENTITIES_LOADING`).

**Home Assistant WebSocket API.** No message is added or changed.

**Stored data and upgrades.** Nothing is stored. `reconnect.attempts` and `disconnect_in_standby` lose their effect and stay in
the file. An external driver whose user switched `disconnect_in_standby` off disconnects in standby as well (ADR 0003).

**Dependencies.** `ha-client` of this workspace. `log` 0.4 (MIT OR Apache-2.0), which is in the tree already, with its feature
`max_level_debug`: see D7 of the design, question CL-4. No new package in `Cargo.lock`.
