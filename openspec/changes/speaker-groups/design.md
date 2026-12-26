# Design

## Context

### Current State Analysis

Measured at `daef712` (`sdk-migration`). Paths are relative to `crates/`.

- **The features** (`intg-hass/src/entities/media_player.rs:25`): 18 entries from the bits of `supported_features`. 524288, `GROUPING`, is not among them, and the living spec says so.
- **An entity stands for itself** (`intg-hass/src/entities/mod.rs`, `put`): each state is converted alone. `Kept` has what is needed from one change to the next. Nothing connects two entities.
- **A command is one call** (`Commands::call`, same file): of the domain of the entity, not waited for. The client can also wait for an answer
  (`ha-client/src/client.rs:210`, `request`) and start any subscription (`:236`, `subscribe`).
- **The integration of an entity** is in the display list, as `pl`. `Display::parse` (`intg-hass/src/display.rs`) reads the list and keeps only sensors.
- **With the component**, a request for the states names the entities the Remotes use (`intg-hass/src/catalog.rs`, `RemoteView::asked`), and the component reports changes only of these. Every entity
  the driver names is also added to the entities the user has chosen for the Remote in Home Assistant (`fake-ha/src/component.rs`, `add_used`).

### What Home Assistant provides

Read in the source of Home Assistant (`dev` at `73b9391`) and of the Music Assistant server (`dev` at `d27a5f1`), December 2026. Tested on a real Home Assistant by the maintainers: a volume command to
a player of a Music Assistant group changes only this player.

- `group_members` is an attribute of the player, with entity identifiers only. It has no candidates; the frontend offers the players of the same integration with `GROUPING`.
- `join` adds players to the player it is called for. `unjoin` removes the player it is called for. There is no action that sets a group.
- Home Assistant runs calls that come one after the other at the same time. Only a call whose answer has come is done.
- Music Assistant: `mass_player_type` is `group` for a permanent group, whose volume and mute state are those of the group. `active_queue` is the queue that plays on the player, or `null` when
  the player has another source. `transfer_queue` stops the source, frees the target from its group, and plays on if the source played.

### What the SDK provides

The types of all features, attributes and commands (integration-rust-sdk#145). No helper for the state of a group: the driver updates every player itself. Nothing is missing.

## Goals / Non-Goals

**Goals**: a Remote shows and changes the groups that Home Assistant can form, with the same rules for every integration. A player that is not configured on the Remote can be a member.

**Non-Goals**: the group volume of integrations other than Music Assistant; the services of HEOS for it; permanent groups as something to create; telling a speaker which permanent group it plays in, which Home Assistant does not report.

## Decisions

### D1. One place knows the groups

`Groups` (`intg-hass/src/entities/groups.rs`) is part of `Kept`. It has for each media player: the name, the integration, whether it can be grouped, whether it is a permanent group, its members, and its state, volume and
mute state. It is fed with every state of a media player, whether it is offered or only followed (D3), and has no I/O. It answers what a player reports, and which calls a command needs.

A change of one player can change what others report. After each state, `Groups` names the players whose group attributes are different from what was reported last, and the catalog updates them with
the state in one step. A player gets a list only when it has changed.

*Alternative:* convert every player of the integration again. Rejected: it sends the media information again and does not say what has changed.

### D2. Members and candidates

- The members are those of Home Assistant in its order. A player that is missing in its own list is added at the end, except a permanent group, which is not one of its speakers.
- When only the leader reports a group, every member gets the members of the leader.
- The candidates are the players of the same integration with `GROUPING`, sorted by name, without the player itself, permanent groups, and players that are unavailable or hidden in Home Assistant. Home Assistant does not
  say which players fit together. A player that does not fit is left out by the integration, and the Remote sees it in the members.
- An unavailable player has no `group_members` in Home Assistant. Its last group stays.
- A player with members and without `GROUPING` reports the members only, and has no feature `grouping`: the group cannot be changed.
- `fixed` is never set: Home Assistant does not report it (SG-3).

### D3. Players the Remote does not use

Without the component every state is reported, and nothing is needed. With it, the driver follows the media players of the integrations that have a used player with `GROUPING`, with `subscribe_entities` of Home Assistant and their
identifiers from the display list. The answer has their states, and each change follows. Players that the Remotes use are left out of it.

The subscription is made after the states were read, and again when the players it needs are different. The states go to `Groups` only: they do not make an entity available.

*Alternative:* name the players in the subscription of the component. Rejected: it would add them to the user's selection of entities for the Remote.

*Alternative:* `state_changed` for all entities. Rejected: every state change of the installation would wake the driver.

### D4. The commands for a group

| Command | Calls |
|---|---|
| `join` | `join` for the leader, or for the permanent group. For a player that is not grouped, for itself |
| `unjoin` | `unjoin` for the player |
| `unjoin` with players | `unjoin` for each of them that is a member of this group |
| `set_group` | `join` for the leader with the missing players, then `unjoin` for the others, the leader last |
| `set_group` without players | For the leader, `unjoin` for all others: it keeps its playback. For a follower, `unjoin` for itself |

`join` comes before `unjoin`, so that the group never ends in between, and the leader is still the one that was asked when players are added.

A command is answered when its first call was sent, as every command (ADR 0003). When a command needs both, the second kind of call waits for the answers to the first, in a task of its own. A failed call is logged as an error, and the
rest is still done. One command at a time changes the groups of an integration; the next one waits.

A member the driver does not know is refused with 404. A command that needs no call succeeds.

### D5. The volume of a group

Only for players of the integration `music_assistant` that are not a permanent group: that one has it as its own volume.

- **The group volume** is the volume of the loudest member that is switched on. Members without a level, that are off, unavailable or not known are left out. `group_muted` is true if all members that report a mute state are muted.
- **A change** moves every member in proportion. With the reference levels `l`, their loudest `b` and the new level `v`: `l + (100 - l) * (v - b) / (100 - b)` for `v` above `b`, and `l * v / b` below.
- **The reference** is the levels before the first change, not those of the moment. Without it, the balance is lost: 8 and 4 become 4 and 2, and then 8 and 6. It ends when the members change, or a member reports a level that is not
  the one it was given.
- **The steps** go from the level that was set last, so that repeated presses add up. A member that reports late does not change it for 2 seconds.
- **A step** is 1 below 10 and above 90, 2 below 30 and above 70, and 3 between, as the default of Music Assistant (SG-1).
- **The calls** are `volume_set` and `volume_mute` for each member. One round of calls for a group is on its way at a time; of the levels that come meanwhile only the last is sent.
- A player that can only be stepped gets `volume_up` or `volume_down`.
- For a player that is not grouped, the attributes are its own, and the commands act on it.

The feature is announced for every player that can be grouped, also one without a volume of its own, since the commands act on the group. When no member can do it, the answer is 400.

*Alternative:* `volume_up` for each member. Rejected: the members step by their own level, and the balance changes.

### D6. Playback transfer

For players of `music_assistant`, permanent groups included. The driver calls `transfer_queue` for the player with `source_player`, and leaves `auto_play` out: Music Assistant then plays on if the source played, and frees the target from
its group.

- **The sources** are the other players with an `active_queue` that play, buffer or are paused, without the followers of a group.
- **Without a source**, the driver takes the first of them that plays, sorted by name. The action of Home Assistant would do it as well, but it can choose the target itself. When none plays, the answer is 400.
- A follower that is given as the source stands for its leader.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Followed players | 200 | The first 200 by identifier, one warning |
| Answer to a call that another waits for | 10 seconds | Counts as failed, and the next call is made |
| Commands that wait for an integration | 8 | 503 |
| Rounds of volume calls | One on its way and one waiting, for each group | The newer level replaces the waiting one |
| Members and candidates | None in the driver | The Remote limits its lists |

## Risks / Trade-offs

Failure Mode Analysis:

- [The connection ends between two calls] → The second is not made, with an error in the log. After connecting, the states show the group as it is.
- [Home Assistant refuses `subscribe_entities`] → A warning. The groups have the players the Remote uses; members that are not known have no name, and the group volume leaves them out.
- [The driver connects again after a standby] → The followed states are read again with the subscription. What `Groups` knows is kept, so nothing disappears in between.
- [A player that plays much reports its position often] → `Groups` compares only what it keeps, so nothing is sent.
- [Two Remotes change one group at the same time] → One after the other. The last one counts.
- [A member is changed by its own buttons during a group change] → After 2 seconds its level is the new reference.
- [An integration leaves out a player without an error] → The members do not change. A Remote shows what is reported.
- [A device takes the volume of the leader for its followers] → Not the case with Music Assistant. It is the reason why the group volume is not offered for others.

## Migration Plan

An addition: rollback is a revert. The living spec changes in one requirement, which excludes groups today.

Verification: unit tests of `Groups` without I/O; tests with the simulated Remote and `fake-ha`, which gets players that can be grouped, `join`, `unjoin`, `transfer_queue` and `subscribe_entities`, with and without the component. Device checks (tasks, group 6) need a
Remote with a firmware that supports groups, and Music Assistant with at least three players and a permanent group.

## Open Questions

None blocks the plan; each has a default the implementation follows.

- **SG-1, the step of the group volume.** Music Assistant has a setting for it, which Home Assistant does not report. Default: the steps in D5, which are those without the setting.
- **SG-2, the other integrations.** Default: `group_volume` only for Music Assistant. The driver would need a list of integrations that were tested with devices.
- **SG-3, members that cannot be removed.** A permanent group of Music Assistant can have them. Home Assistant does not report it, and removing one ends the playback of the group. Default: the command is passed on. Alternative: ask Home Assistant for an attribute.
- **SG-4, transfer from a player that is off or idle.** It can still have a queue, but Home Assistant does not show whether there is one. Default: not offered as a source, and passed on when it is given.
