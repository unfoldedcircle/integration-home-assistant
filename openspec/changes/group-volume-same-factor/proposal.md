# Proposal

## Why

Home Assistant has no volume for a group of players, so the driver calculates it from the members. When the group gets louder, every member moves towards 100 today: with 40 and 20, a group volume
of 80 gives 80 and 73. The quiet player gets louder much faster than the loud one, and the balance the user has set is gone. The recommendation of the Integration API has changed for this reason
([core-api#123](https://github.com/unfoldedcircle/core-api/pull/123)): all members change by the same factor. The speaker groups are not released yet, so no installation knows the old behaviour.

## What Changes

- **A louder group keeps the ratio of its members**: 40 and 20 become 80 and 40. With the group at 100, only the loudest member is at 100.
- A quieter group stays as it is: that was the same factor already.

Not part of it: the steps of the volume keys, the levels a change is calculated from, and the volume of a permanent group, which Music Assistant calculates.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-player-entity`: the levels the members get when the group volume is raised.

## Impact

**Integration API.** No message changes. The command `group_volume` and its attribute are those of version 0.22.0 of the draft.

**Home Assistant WebSocket API.** The same `call_service` with `media_player.volume_set`, with other levels.

**Stored data.** None. Identifiers, configuration and identity stay as they are.

**Dependencies.** None.
