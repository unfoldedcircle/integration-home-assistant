# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Display information (`crates/intg-hass/src/display.rs`)

- [x] 1.1 `Display`: the display list, the translations with their order of lookup, the language of Home Assistant; with the unit tests of the released driver (D2, D3).
- [x] 1.2 Reading it beside the events, with its limit, and best effort (D1).

## 2. Catalog

- [x] 2.1 Reading in two steps for the first list, the component and the requests of a Remote; the language in `RemoteView` (D1, D3).
- [x] 2.2 The change to an empty state (D1).

## 3. Entities (`crates/intg-hass/src/entities/`)

- [x] 3.1 `sensor.rs`: sensors and binary sensors.
- [x] 3.2 `number.rs`: the definition, the arithmetic and the commands, with the numbers in `Commands` (D4, D5).

## 4. Verification

- [x] 4.1 Tests with the simulated Remote: a precision, a translation and a language that change, a display list that fails or does not come, several steps in quick succession.
- [x] 4.2 Compare with the released driver: generated sensors, numbers and commands, and a real Home Assistant, reading only; recorded in the design.
- [x] 4.3 Progress in `docs/sdk-migration/PLAN.md`. No `CHANGELOG.md` entry before the driver can be used (M8).

## Workflow follow-up

### 5. Device checks (maintainers, with a Remote; can wait for M7d)

Open when this change was archived. They are tracked, with their results, in [docs/sdk-migration/DEVICE-CHECKS.md](../../../../docs/sdk-migration/DEVICE-CHECKS.md), and are a condition of gate G2.

- 5.1 How a Remote shows a whole number that is written `21.0`: a sensor with and without decimal places, and a number.
- 5.2 A slider whose range changes in Home Assistant while it is shown (EV-2).
- 5.3 A sensor with translated texts, then another language on the Remote.
