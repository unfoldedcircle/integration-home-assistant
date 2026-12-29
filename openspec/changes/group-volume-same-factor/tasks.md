# Tasks

## 1. The group volume (`crates/intg-hass/src/entities/groups.rs`)

- [x] 1.1 `Volume::wanted`: one factor in both directions (D1). Unit tests, which fail without the change: 40 and 20 to 80 and to 100, a member at 0, and 8 and 4 to 100 and back.

## 2. Verification

- [x] 2.1 The verification lines of `openspec/config.yaml`.
- [x] 2.2 `CHANGELOG.md`: no entry of its own. The speaker groups are not released yet, and their entry under "Unreleased" does not name the calculation.

## Workflow follow-up

- Device check 6.2 of `speaker-groups`, in [docs/sdk-migration/DEVICE-CHECKS.md](../../../docs/sdk-migration/DEVICE-CHECKS.md), is made with this change.
