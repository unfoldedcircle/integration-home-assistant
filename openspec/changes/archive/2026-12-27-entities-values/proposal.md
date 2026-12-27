# Proposal

## Why

The driver on the SDK offers the entities that are switched and set (M6, M7a). This change (M7b of the
[migration plan](../../../../docs/sdk-migration/PLAN.md)) adds those with a value: sensors, binary sensors and numbers. They need more than
the state of Home Assistant: how a value is displayed, its translation, and for a number the value that is expected after a command.

## What Changes

- **Sensors and binary sensors**, with the device classes, labels, units, decimal places and translations of today.
- **Numbers, input numbers and counters**, with the rounding, the limits and the calculated steps of today.
- **The display list and the translations of Home Assistant** are read before the states, as today, in the language of the Remote. With several
  Remotes that is the one the driver names to Home Assistant (EV-5).
- What the SDK does differently, as agreed: a command to a sensor and an unknown command of a number are answered with 501 instead of
  400, a whole number is written `21.0`, and a changed range of a number is told at once.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sensor-entity`, `number-entity`: the differences above.
- `home-assistant-connection`: when the states are read again; 3 seconds in all for the display information (EV-4).

## Impact

**Integration API.** A sensor has an empty list of features, before it had none, as with the select (M7a).

**Home Assistant WebSocket API.** The same messages. The display list is read before each reading of the states.

**Stored data and upgrades.** Identifiers, types, device classes and options are those of the released driver, to be compared side by side.

**Dependencies.** None.
