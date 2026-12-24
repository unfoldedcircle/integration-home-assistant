# Proposal

## Why

The driver on the SDK offers switches and buttons (M6). This change (M7a of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) adds four more entity types: light, cover, climate and select. Their
conversions and commands are those of the released driver.

## What Changes

- **Lights, covers, climate devices, selects and input selects** are offered, with the features, attributes and services of today.
- **An attribute that Home Assistant no longer gives stays left out**, as today. ADR 0003 wanted to report it as `null`. That is taken
  back until a Remote shows it as "no value" for every entity type (EB-1).
- **A climate command with a mode and a temperature works** (D-CM-6). Home Assistant refuses the call of today, so neither is set.
- What the SDK does differently, as agreed: an unknown command is answered with 501 instead of 400, a parameter out of its range is refused
  instead of ignored (D-LT-6), `cycle` is always sent, and a climate device has a temperature range only if both limits are known.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `entity-catalog`: what the entity states hold for an attribute without a value.
- `light-entity`, `cover-entity`, `climate-entity`, `select-entity`: the differences above.

## Impact

**Integration API.** The attributes `fan_mode`, `target_temperature_high` and `target_temperature_low` of a climate device are no longer sent (EB-4). A select has an empty list of features, before it had none.

**Home Assistant WebSocket API.** `set_hvac_mode` with a temperature becomes two calls.

**Stored data and upgrades.** Identifiers, types, features and options are those of the released driver, compared side by side.

**Dependencies.** None.
