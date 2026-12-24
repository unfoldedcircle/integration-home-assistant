# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Settings (`crates/intg-hass/src/settings/`)

- [x] 1.1 `stored.rs`: the form of the file, the generous reading of numbers and switches, `parse` without content in its errors (D1, D2).
- [x] 1.2 `mod.rs`: the settings with their defaults and checks, the address, the environment, `SettingsStore` with `load`, `store` and `access` (D3 to D6).
- [x] 1.3 Dependencies `serde`, `serde_json`, `url`; no new package in `Cargo.lock`.
- [x] 1.4 The driver loads its settings at the start, ends with an error when `UC_HASS_URL` cannot be used, and logs when a setup is needed.

## 2. Tests

- [x] 2.1 A stored file of each format: 0.2.0, 0.6.0, 0.7.0, 0.8.0 and 0.13.0, with what each lacks at its default.
- [x] 2.2 A part of a group, unknown members, a file written by hand, damaged files that stay, settings out of range, 100 attempts, the schemes of an address.
- [x] 2.3 The environment: before the file, an empty value, an address that cannot be used, a valid one with a stored one that is not.
- [x] 2.4 Written: every member in the form of the released driver, the mode of the file, a file that cannot be written.
- [x] 2.5 The files of the Remote: each on its own, read anew, never stored.
- [x] 2.6 No error and no `Debug` output shows the token.
- [x] 2.7 The program ends with exit code 1 when `UC_HASS_URL` cannot be used.
- [x] 2.8 An empty `UC_HASS_TOKEN` is an error in the log (SS-3).

## 3. Comparison and documents

- [x] 3.1 Compare with the released driver over many files and environments, in both directions; record the result in `design.md`. The program is not kept.
- [x] 3.2 Progress in section 11 of `docs/sdk-migration/PLAN.md`.
- [x] 3.3 `CHANGELOG.md`: no entry with this change, since no release uses it; the entries for `UC_HASS_RECONNECT_ATTEMPTS`, the read-only file and the mode of the stored file come with the change that makes the driver usable (M8). The README is changed with M10.
