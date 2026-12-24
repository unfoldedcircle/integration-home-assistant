# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Entities (`crates/intg-hass/src/entities/`)

- [ ] 1.1 `light.rs` and `color.rs`: features, colour, colour temperature, commands, with the ranges in `Commands` (D1, D3).
- [ ] 1.2 `cover.rs`, `climate.rs` (D4), `select.rs`.
- [ ] 1.3 Unit tests of the conversions, with the cases of the released driver.

## 2. Verification

- [ ] 2.1 `tests/entities.rs`: every command and refusal, a range that changes, an attribute without a value.
- [ ] 2.2 Compare with the released driver: generated entities and commands, and a real Home Assistant, reading only; recorded in the design.
- [ ] 2.3 Progress in `docs/sdk-migration/PLAN.md`. No `CHANGELOG.md` entry before the driver can be used (M8).

## 3. Device checks (maintainers, with a Remote; can wait for M7d)

- [ ] 3.1 A light with colour and colour temperature: set both, switch it off and on, standby and wake-up while it is off, and restart the Remote while the light shows a colour temperature after a colour (EB-1).
- [ ] 3.2 A cover with a position, a select, and a thermostat if there is one: the display of whole temperatures, which are written `21.0`, and what changes with its mode and while it is unavailable (EB-2).
