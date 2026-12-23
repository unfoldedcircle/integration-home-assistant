# Proposal

## Why

What the driver does is only described by its code, the README, the changelog and the history of
its issues and pull requests. The driver is planned to move from its own implementation of the
Integration API to the Rust integration SDK. A move that is checked against the code it replaces
loses behaviour users rely on and cannot show where it differs on purpose. Above all, an
existing installation must keep working after it, without a new setup.

This change writes the behaviour of the released driver 0.20.x down as living specs, so that
the move, and every later change, is planned and checked against them.

## What Changes

- No code changes. This change adds specs only.
- The behaviour of the released driver becomes the baseline of `openspec/specs/`.
- The baseline specifies what is specific to this driver. The generic Integration API
  (authentication of a Remote, message framing, the requests for the driver's metadata) is
  specified in integration-rust-sdk and named here only where this driver deviates from it or
  where something must be preserved.
- The Home Assistant side is specified in full, as what is exchanged with Home Assistant over
  its WebSocket API, including the messages of the Unfolded Circle component for Home Assistant.
- The baseline states what driver 0.20.x does. Known defects are **not** written as
  requirements. Each is listed in [dispositions.md](dispositions.md) with a decision: keep, fix,
  defer or drop. The fix of a defect is not part of the baseline either: it is a spec delta of
  the later change that makes it.
- Each requirement names its evidence in [traceability.md](traceability.md).

The change is written and reviewed in batches, one pull request per batch. Batch 1 is
`driver-configuration`, to agree on the form.

## Capabilities

### New Capabilities

- `driver-configuration`: what an installation has stored and refers to: the stored Home
  Assistant settings and their format, the formats of earlier versions that must still be read,
  the other sources of settings and their order, connection data provided by the Remote, and
  the driver identifier.
- `entity-catalog`: which Home Assistant entities the driver offers to a Remote, the entity
  identifiers, the mapping from a Home Assistant domain to an entity type, names, and the
  available and the subscribed entities.
- `driver-setup`: the setup and reconfiguration flow, its pages and fields, and the errors
  shown to the user.
- `home-assistant-connection`: the Home Assistant WebSocket API as the driver uses it:
  authentication, requests, subscriptions, the messages of the Home Assistant component.
- `connection-lifecycle`: connecting, reconnecting, the heartbeat, standby and wake of the
  Remote, and how the state of the connection is reported.
- `switch-entity`, `button-entity`, `light-entity`, `cover-entity`, `climate-entity`,
  `sensor-entity`, `number-entity`, `select-entity`, `remote-entity`, `media-player-entity`:
  per entity type, the Home Assistant entities it is made from, its features, attributes and
  states, and the Home Assistant service each command calls.
- `media-browsing`: browsing and searching the media of a media player.
- `voice-assist`: the voice-assistant entity, a voice session with a Home Assistant Assist
  pipeline, the audio format and error reporting.
- `driver-runtime`: environment variables, the command line, logging, the settings of the
  WebSocket server, and the advertisement on the network.
- `packaging-release`: the build targets, the container image, the release archives and
  versioning.

### Modified Capabilities

None. There are no living specs yet.

## Impact

- `openspec/specs/` gets its first capabilities when this change is archived.
- No effect on the released driver, on what an installation has stored, or on the Integration
  API and Home Assistant WebSocket API messages used.
- No new dependencies.
- The changes of the move to the SDK are written as deltas against these specs.
