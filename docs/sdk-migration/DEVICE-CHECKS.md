# Open device checks of archived changes

Checks that were still open when their change was archived. Gate G2 of the [migration plan](PLAN.md) needs a result for each. The checks of the changes that are not archived are in their tasks, in
[openspec/changes](../../openspec/changes); differences from the released driver are in [DIFFERENCES.md](DIFFERENCES.md).

**Where**: *desktop* can be done with a simulated Remote and its user interface on a computer, against a real Home Assistant. *Remote* needs a device. A check that was done on a desktop only says so in its result.

**Result**: `ok`, or `failed` with the issue or change that follows from it, with the date, the versions and where it was run. Empty: not done. A check that `follow-used-entities` can affect is done again
after it.

## entity-catalog

[Change](../../openspec/changes/archive/2026-12-27-entity-catalog/tasks.md). `follow-used-entities` changes this path without the component: 4.2 and 4.3 are done before it is implemented.

| ID | Check | Where | Result |
|---|---|---|---|
| 4.1 | The first setup of entities: the list, adding several entities one after the other, with and without the component | Desktop | |
| 4.2 | An entity in use is removed from Home Assistant and added again: unavailable, then usable | Desktop | ok (2026-12-27, desktop, without the component, driver `b479e2d`, core `0.89.0-bt-13-g5609117`, Home Assistant 2026.12.3). A toggle helper: unavailable once deleted, back by itself once created again, and switched with a command of the Remote |
| 4.3 | Restart Home Assistant while the Remote is awake: what the user interface shows until all entities are back (EC-1) | Desktop | ok (2026-12-27, desktop, without the component, driver `b479e2d`, core `0.89.0-bt-13-g5609117`, Home Assistant 2026.12.3). A light, a sensor, a button and a media player were unavailable for 70 to 105 seconds, and all came back by themselves. Two of them had their last state for a second in between |
| 4.4 | Standby and wake-up with the button of an entity; how often the log shows more than one attempt (EM-13) | Remote | |
| 4.5 | With the component and two Remotes: both keep their entities | Remote, or two simulated ones | |

## entities-values

[Change](../../openspec/changes/archive/2026-12-27-entities-values/tasks.md).

| ID | Check | Where | Result |
|---|---|---|---|
| 5.1 | How a Remote shows a whole number that is written `21.0`: a sensor with and without decimal places, and a number | Desktop | |
| 5.2 | A slider whose range changes in Home Assistant while it is shown (EV-2) | Desktop | |
| 5.3 | A sensor with translated texts, then another language on the Remote | Desktop | |

## speaker-groups

[Change](../../openspec/changes/archive/2026-12-27-speaker-groups/tasks.md). They need a firmware, or a simulated Remote, that supports groups, Home Assistant 2026.12 or newer, and Music Assistant with three
players and a permanent group.

| ID | Check | Where | Result |
|---|---|---|---|
| 6.1 | Add, remove and set players, through the leader and through a follower, while playing. A player that is not configured on the Remote | Desktop | |
| 6.2 | The group volume with players of different levels: held keys, down to 0 and back, and a level changed at a player in between | Desktop, held keys on a Remote | |
| 6.3 | The permanent group: its volume, and adding and removing a speaker, also one that is part of it permanently (SG-3) | Desktop | |
| 6.4 | A transfer while playing and while paused, to a player alone and to a follower | Desktop | |
| 6.5 | With and without the Unfolded Circle component. With it, the selection of entities in Home Assistant is unchanged | Desktop | |
| 6.6 | `join`, `unjoin` and `set_group` with another integration, if a system is available | Desktop | |
