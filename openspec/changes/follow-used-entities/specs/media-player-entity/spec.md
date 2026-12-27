# media-player-entity Specification Delta

## ADDED Requirements

### Requirement: A player that Home Assistant no longer has is in no group

After each connection to Home Assistant, once the driver has read the media players it follows, one that Home Assistant has no state of SHALL NOT be a member, a candidate or a transfer source of another
player because of what the driver knew of it before. The same SHALL hold for a player that has left the entity registry, once the registry is read. Until then, the groups known last SHALL stay. An
unavailable player is not gone: "The last group of an unavailable player stays" holds for it.

#### Scenario: Player removed during the standby

- **GIVEN** a Remote that uses only `media_player.living_room`, which leads a group with `media_player.kitchen`
- **WHEN** the kitchen is removed from Home Assistant while the Remote is in standby, and the Remote wakes up
- **THEN** the Remote gets `group_members` and `group_candidates` of the living room without the kitchen

#### Scenario: Player deleted during the standby

- **GIVEN** the same group
- **WHEN** the kitchen is deleted in Home Assistant, with its entry in the entity registry, while the Remote is in standby, and the Remote wakes up
- **THEN** the Remote gets `group_members` of the living room without the kitchen

#### Scenario: Group that is still there after the standby

- **GIVEN** the same group, and the Home Assistant component
- **WHEN** the Remote wakes up and asks for the entity states before Home Assistant has sent the state of the kitchen
- **THEN** the living room has the members it had before the standby

#### Scenario: Leader that is unplugged during the standby

- **GIVEN** a Remote that uses only `media_player.living_room`, in a group that only its leader `media_player.bedroom` reports
- **WHEN** the bedroom is `unavailable` after the standby, without `group_members`
- **THEN** the living room has the same members as before

### Requirement: The players of another Home Assistant are not known

When the driver connects with other settings or to another address than before, it SHALL NOT use what it knew of the media players until then: their states, their groups and their integrations. It SHALL
NOT name a player in a request to Home Assistant because the one before had it.

#### Scenario: Other address

- **GIVEN** a Remote that uses `media_player.living_room`, in a group with `media_player.kitchen`
- **WHEN** the driver connects to another Home Assistant, which has the living room only
- **THEN** the living room has no members, and Home Assistant gets no `subscribe_entities` that names the kitchen

## MODIFIED Requirements

### Requirement: The clock difference is learned from the events of Home Assistant

For each state change of Home Assistant that carries the time at which it was fired, of any entity the driver follows, the
driver SHALL note the time of its arrival minus that time. `home-assistant-connection` defines which changes carry it. The clock difference SHALL be the
smallest of the values of the last 32 such changes: a change arrives right after it was fired, so
the smallest value is the nearest to the true difference.

#### Scenario: Event that arrived late

- **GIVEN** three changes that arrived 5 seconds, 20 milliseconds and 3 seconds after they were fired
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:00.020Z`

#### Scenario: Clock of the server that was set

- **GIVEN** one change that arrived at the time it was fired, and after it 32 changes that arrived 10 seconds after theirs
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:40:05+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:40:15.000Z`

#### Scenario: States of a new subscription

- **GIVEN** a media player that was paused an hour ago
- **WHEN** the driver connects and gets its state with the first event of the subscription
- **THEN** the clock difference is not learned from it
