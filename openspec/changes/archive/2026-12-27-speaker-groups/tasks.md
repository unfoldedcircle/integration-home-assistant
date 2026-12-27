# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`. Group 1 comes first. 2 and 3 are independent of each other. 4 needs both, 5 needs 4.

## 1. Gates

- [x] 1.1 **Gate:** the contract of core-api#123 is agreed.
- [x] 1.2 **Gate:** the SDK has the speaker groups and the playback transfer (integration-rust-sdk#145). `Cargo.toml`: the new revision of both crates. Until then a revision of the pull request, and no merge.

## 2. Groups (`crates/intg-hass/src/entities/groups.rs`)

- [x] 2.1 `Groups`: members, candidates and what has changed (D1, D2). Unit tests: names, the player missing in its own list, only the leader reports, a permanent group, a group that cannot be changed, an unavailable player, another integration, hidden and unavailable candidates, a list that did not change.
- [x] 2.2 The calls for `join`, `unjoin` and `set_group` (D4). Unit tests: every row of the table, for the leader, a follower, a permanent group and a player alone; an unknown member; a member of another group; nothing to do.
- [x] 2.3 The group volume and mute state (D5). Unit tests: the loudest member; members that are off, unknown or without a level; 8 and 4 down to 4 and back; to 0 and back; to 100 and back; repeated steps before a report; a report that ends the reference; mute with a member that cannot; no member with a level.
- [x] 2.4 The sources of a transfer and the choice without one (D6). Unit tests: followers, the target itself, a player with another source, paused and idle players, a follower as the source.

## 3. Home Assistant (`crates/fake-ha`, `crates/intg-hass/src/display.rs`)

- [x] 3.1 `Display`: the integration of the media players, and whether they are hidden. Unit tests.
- [x] 3.2 `fake-ha`: players that can be grouped, with `join`, `unjoin`, `music_assistant.transfer_queue`, and `subscribe_entities` with its short form of a state. A call can be answered late, or fail. Tests of its messages.

## 4. Media player and catalog (`crates/intg-hass/src/entities`, `crates/intg-hass/src/catalog.rs`)

- [x] 4.1 The features and attributes, and the updates of other players in one step with a state (D1).
- [x] 4.2 The commands: one at a time for an integration, the second calls in a task, the rounds of volume calls (D4, D5, D6).
- [x] 4.3 The followed players with the component: the subscription, its states and changes, a changed set, the limit of 200 (D3). Unit tests for reading the short form: added, changed and removed attributes, a removed entity.

## 5. Verification

- [x] 5.1 Tests with the simulated Remote, with and without the component: a group reported to all its members; `join` through a follower; `set_group` with players to add and to remove in the right order; a failed first call; the group volume with a member that is not configured; a transfer with and without a source; a standby in between.
- [x] 5.2 With the component: the entities chosen for the Remote stay the same.
- [x] 5.3 `CHANGELOG.md`, the README, and `docs/sdk-migration/DIFFERENCES.md`: speaker groups as new in the driver on the SDK. Progress in `docs/sdk-migration/PLAN.md`.

## Workflow follow-up

### 6. Device checks (maintainers)

Open when this change was archived. They are tracked, with their results, in [docs/sdk-migration/DEVICE-CHECKS.md](../../../../docs/sdk-migration/DEVICE-CHECKS.md), and are a condition of gate G2.

On a Remote with a firmware that supports groups, Home Assistant 2026.12 or newer, and Music Assistant with three players and a permanent group.

- 6.1 Add, remove and set players, through the leader and through a follower, while playing. A player that is not configured on the Remote.
- 6.2 The group volume with players of different levels: held keys, down to 0 and back, and a level changed at a player in between.
- 6.3 The permanent group: its volume, and adding and removing a speaker, also one that is part of it permanently (SG-3).
- 6.4 A transfer while playing and while paused, to a player alone and to a follower.
- 6.5 With and without the Unfolded Circle component. With it, the selection of entities in Home Assistant is unchanged.
- 6.6 `join`, `unjoin` and `set_group` with another integration, if a system is available.
