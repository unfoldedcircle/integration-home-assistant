# Proposal

## Why

Users want to group speakers from the Remote, as Home Assistant and the apps of multi-room systems allow. The Integration API gets speaker groups and a
playback transfer for the media player ([core-api#123](https://github.com/unfoldedcircle/core-api/pull/123)), and the SDK the types for them
([integration-rust-sdk#144](https://github.com/unfoldedcircle/integration-rust-sdk/pull/144)). The
[migration plan](../../../../docs/sdk-migration/PLAN.md) has speaker groups as a change of their own on the SDK (D-MP-1).

**Gates:** the contract of core-api#123 is agreed, and the SDK has integration-rust-sdk#145. Until then the implementation can use a revision of that pull request and is not merged.

## What Changes

- **Groups of every integration with the feature `GROUPING`**: a media player reports its group and the players that can be added to it. A Remote can add and
  remove players and set the exact group.
- **The volume of a group, for the players of Music Assistant**: Home Assistant has none, and changes only the player it is called for. The driver calculates it from the
  members. Other integrations follow once their devices are tested.
- **Playback transfer, for the players of Music Assistant**: with the action `music_assistant.transfer_queue`. Home Assistant has no action for all integrations.
- **With the Unfolded Circle component**, the driver follows the other players of the same integration with a subscription of Home Assistant itself. The component
  reports only the entities a Remote uses.

Not part of it: creating or deleting permanent groups, the group volume of other integrations, and the driver of today (#142 is the reference for its rules).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-player-entity`: groups, group volume and playback transfer.
- `home-assistant-connection`: the subscription to the players that can be grouped, and calls of a service that wait for one another.

## Impact

**Integration API.** The features `grouping`, `group_volume`, `group_mute` and `transfer_playback` with their attributes and commands, in version 0.22.0 of the draft. An older Remote ignores them.

**Home Assistant WebSocket API.** `call_service` with `media_player.join`, `media_player.unjoin` and `music_assistant.transfer_queue`; `subscribe_entities` with
`entity_ids`, and `unsubscribe_events`. From the display list of the entity registry, which is read already, the integration of the media players.

**Stored data.** None. Identifiers, configuration and identity stay as they are.

**Dependencies.** None. The SDK moves to a revision with the speaker groups.
