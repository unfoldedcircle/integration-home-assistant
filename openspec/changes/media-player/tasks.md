# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Clock (`crates/intg-hass/src/clock.rs`)

- [x] 1.1 The difference of the clocks and the converted times, with the unit tests of the released driver (D4).
- [x] 1.2 The events of the connection feed it.

## 2. Entity (`crates/intg-hass/src/entities/media_player.rs`)

- [x] 2.1 The definition and the attributes (D3, D5).
- [x] 2.2 A number instead of a text: passed on as text, with one warning for each entity and attribute (D3).
- [x] 2.3 The commands.

## 3. Media (`crates/intg-hass/src/entities/media.rs`)

- [x] 3.1 The requests, the items, the pages and the errors, with the unit tests of the released driver (D2, D6).

## 4. Verification

- [x] 4.1 Tests with the simulated Remote: attributes, a player that is switched off, changed features, a title and a list entry that are numbers, the position after a standby, every command, browsing, searching, errors and a lost connection. An item with an empty type that is browsed, searched in and played (MP-5).
- [x] 4.2 Compare with the released driver: generated players, commands and lists, and a real Home Assistant, reading only; recorded in the design.
- [x] 4.3 Progress in `docs/sdk-migration/PLAN.md`. No `CHANGELOG.md` entry before the driver can be used (M8).

## 5. Device checks (maintainers, with a Remote)

- [ ] 5.1 The device checks that were left for M7d: `entities-basic` group 3, `entities-values` group 5 (tracked in `docs/sdk-migration/DEVICE-CHECKS.md`), `remote-entity` group 3.
- [ ] 5.2 A player: the position while playing, after a pause and after a standby, the image, volume and source, and switched off and on.
- [ ] 5.3 Browsing and searching, also in a media source, and playing what was found, also an item that Home Assistant gives with an empty type (MP-5).
- [ ] 5.4 A player whose features change while it is shown and while an activity uses it (MP-1).
