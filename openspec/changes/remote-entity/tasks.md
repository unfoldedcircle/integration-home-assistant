# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Entity (`crates/intg-hass/src/entities/remote.rs`)

- [x] 1.1 The definition and the state.
- [x] 1.2 The commands (D1, D2).

## 2. Verification

- [x] 2.1 The commands in `tests/entities.rs`, with the refusals.
- [x] 2.2 Compare with the released driver: generated remotes and commands; recorded in the design.
- [x] 2.3 Progress in `docs/sdk-migration/PLAN.md`. No `CHANGELOG.md` entry before the driver can be used (M8).

## 3. Device checks (maintainers, with a Remote; can wait for M7d)

- [ ] 3.1 A button with a command of a remote, pressed and held, and a sequence.
