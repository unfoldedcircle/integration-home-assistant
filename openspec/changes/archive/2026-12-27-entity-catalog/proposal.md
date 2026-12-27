# Proposal

## Why

The driver on the SDK is connected to Home Assistant (M5) and offers nothing. This change (M6 of the
[migration plan](../../../../docs/sdk-migration/PLAN.md)) gives a Remote the entities of Home Assistant, as
[ADR 0003](../../../../docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md) decided: the SDK has them all,
and the driver keeps them current. It is the base of every entity type, and brings the two simplest ones.

## What Changes

- **The whole list after each connect**, then every change as Home Assistant reports it. The SDK finds out what is new, different
  or gone, and answers the requests of a Remote (D-EC-5).
- **A Remote is told at once** when an entity is new, removed or renamed, or changes its name, features or options. Today it learns
  that with its next request (ADR 0003, instead of D-EC-14).
- **After a wake-up a Remote gets current states**: its request waits until the driver has read them, at most 5 seconds. It does not
  wait after a failed attempt to connect.
- **The path with the Home Assistant component** stays as it is: the same messages, and the component decides what is offered. Since it
  reports only the entities a Remote uses, it is asked again for each request of a Remote, as today.
- **Switches and buttons**, with input booleans, input buttons, scripts and scenes. The plan had them in M7a; here they show that the
  base works. The other types follow in M7a to M7d.
- **The client reports removed entities**, which it ignored so far.

Moved to M9: the voice assistant entity. The plan wanted a placeholder here, which a user could select and which would do nothing.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `entity-catalog`: the entities are kept, and changes are told at once.
- `home-assistant-connection`: the event of a removed entity is read, and the states are read once for each connection.
- `switch-entity`, `button-entity`: the code for an unknown command; the feature `press`; the availability of a button.

## Impact

**Integration API.** `entity_available` and `entity_removed` are sent for the first time. `available_entities` has no attributes any
more (ADR 0003); `entity_states` and `entity_change` have them. `entity_change` holds only what changed (D-EC-11).

**Home Assistant WebSocket API.** No new message. Without the component `get_states` is sent once for each connection instead of once
for each request of a Remote.

**Stored data and upgrades.** Entity identifiers, types and names are the ones of the released driver. Checked against a real Home
Assistant: see the design.

**Dependencies.** None.
