# Proposal

## Why

The driver on the SDK offers all entities but remotes, media players and the voice assistant. This change (M7c of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) adds the remotes.

## What Changes

- **Remotes** with the features, the state and the commands of today.
- What the SDK does differently, as agreed (D-RM-6 and section 5.1 of the migration plan): a parameter of the wrong type is refused with 400 instead of left out,
  `repeat` 0 counts as 1, the upper limits of the Integration API hold, a sequence without entries is refused, and `stop_send` and unknown commands are answered with 501
  instead of 400.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `remote-entity`: the differences above.

## Impact

**Integration API, stored data.** Identifier, type and features are those of the released driver.

**Home Assistant WebSocket API.** The same service calls. `delay_secs` and `hold_secs` no longer have rounding noise: 0.1 instead of 0.10000000149.

**Dependencies.** None.
