# media-player-entity Specification Delta

## ADDED Requirements

### Requirement: A player that can be grouped has the feature grouping

The driver SHALL list `grouping` for a media player with the value 524288 in `supported_features`. For such a player of the integration `music_assistant` it SHALL list `group_volume` and `group_mute` as well, unless the
player is a permanent group. For every player of that integration it SHALL list `transfer_playback`. A permanent group is a player with the `mass_player_type` `group`.

#### Scenario: Player of any integration

- **GIVEN** `media_player.kitchen` of the integration `sonos` with `supported_features` 524288
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the feature `grouping`, and not `group_volume`, `group_mute` or `transfer_playback`

#### Scenario: Player of Music Assistant

- **GIVEN** `media_player.kitchen` of the integration `music_assistant` with `supported_features` 524288
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the features `grouping`, `group_volume`, `group_mute` and `transfer_playback`

#### Scenario: Permanent group

- **GIVEN** `media_player.downstairs` of the integration `music_assistant` with `supported_features` 524292 and the `mass_player_type` `group`
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the features `grouping`, `volume` and `transfer_playback`, and not `group_volume` or `group_mute`

### Requirement: Every member reports the group

The driver SHALL give a media player the attribute `group_members` with the members Home Assistant reports, in their order, each with its identifier and, if it is known, its name in Home Assistant. A player that is
missing in the list of its own group SHALL be added at the end, except a permanent group. When only the leader reports the group, every member SHALL have the same members as the leader. A player that is not grouped SHALL have an empty list.

#### Scenario: Group of two

- **WHEN** Home Assistant reports `group_members` with `media_player.living_room` and `media_player.kitchen` for both players
- **THEN** both media players have these two members, the living room first, with their names

#### Scenario: Only the leader reports the group

- **WHEN** Home Assistant reports the two members only for `media_player.living_room`
- **THEN** `media_player.kitchen` has the same members

#### Scenario: Permanent group

- **WHEN** Home Assistant reports the member `media_player.kitchen` for the permanent group `media_player.downstairs`
- **THEN** `media_player.downstairs` has the member `media_player.kitchen`, and not itself

#### Scenario: Group that cannot be changed

- **WHEN** Home Assistant reports members for a player without the value 524288
- **THEN** the media player has the attribute `group_members`, and not the feature `grouping`

### Requirement: The last group of an unavailable player stays

When Home Assistant reports a media player without the attribute `group_members`, the driver SHALL keep the members it had before.

#### Scenario: Player that is unplugged

- **GIVEN** `media_player.kitchen` in a group with `media_player.living_room`
- **WHEN** Home Assistant reports `media_player.kitchen` as `unavailable`, without `group_members`
- **THEN** the members of `media_player.kitchen` are the same as before

### Requirement: The candidates are the players of the same integration

A media player with the feature `grouping` SHALL have the attribute `group_candidates` with the other players of its integration that have the value 524288, sorted by name. Permanent groups, unavailable players and
players hidden in Home Assistant SHALL be left out. The players SHALL be the same whether a Remote uses them or not.

#### Scenario: Two integrations

- **GIVEN** the players `living_room`, `kitchen` and `bedroom` of `sonos`, and `office` of `heos`, all with grouping
- **WHEN** a Remote asks for the entity states
- **THEN** `media_player.living_room` has the candidates bedroom and kitchen, and not the office

#### Scenario: Player that the Remote does not use

- **GIVEN** Home Assistant with the Unfolded Circle component, and a Remote that uses only `media_player.living_room`
- **WHEN** the Remote asks for the entity states
- **THEN** `media_player.living_room` has the candidates bedroom and kitchen

### Requirement: A changed group is reported for every player it concerns

When a group, its volume, the candidates or the transfer sources change, the driver SHALL send the changed attributes for each player they have changed for, also when Home Assistant reports only one of the players. It SHALL
NOT send a list that has not changed.

#### Scenario: Third player joins

- **GIVEN** a Remote that uses the players of the living room, the kitchen and the bedroom, the first two in a group
- **WHEN** the bedroom joins the group in Home Assistant
- **THEN** the Remote gets the new members for all three players

#### Scenario: Next track

- **WHEN** only the title of a grouped player changes
- **THEN** the Remote gets the title, and none of the group attributes

### Requirement: A group is changed at its leader

For `join` the driver SHALL call `media_player.join` with the players as `group_members` for the leader of the group, for the permanent group, or for the player itself if it is not grouped. For `unjoin` it SHALL call `media_player.unjoin` for the player.
For `unjoin` with players it SHALL call it for each of them that is a member of this group, and for no other. A player that is not known SHALL be refused with 404, one of another integration with 400.

#### Scenario: Add a player through a follower

- **GIVEN** a group of the living room, which leads, and the kitchen
- **WHEN** a Remote sends `join` with `media_player.bedroom` for `media_player.kitchen`
- **THEN** the driver calls `media_player.join` for `media_player.living_room` with `group_members` `media_player.bedroom`

#### Scenario: Remove a player of another group

- **GIVEN** the bedroom is in a group with the office, and the living room in one with the kitchen
- **WHEN** a Remote sends `unjoin` with `media_player.bedroom` for `media_player.living_room`
- **THEN** the command is answered with 200, and the driver calls no service

### Requirement: set_group adds players before it removes others

For `set_group` the driver SHALL call `media_player.join` for the leader with the players that are missing, and then `media_player.unjoin` for the members that are not wanted, the leader last. It SHALL send the second kind of call after Home Assistant
has answered the first, or after 10 seconds. It SHALL answer the command after the first call was sent. A failed call SHALL be logged as an error, and the others SHALL still be made.

#### Scenario: Replace a member

- **GIVEN** a group of the living room, which leads, and the kitchen
- **WHEN** a Remote sends `set_group` with `media_player.bedroom` for `media_player.living_room`
- **THEN** the driver calls `media_player.join` with the bedroom for the living room, and after the answer `media_player.unjoin` for the kitchen

#### Scenario: Group as it is wanted

- **GIVEN** a group of the living room and the kitchen
- **WHEN** a Remote sends `set_group` with `media_player.kitchen` for `media_player.living_room`
- **THEN** the command is answered with 200, and the driver calls no service

### Requirement: set_group without players lets a player play alone

For `set_group` with an empty list, the driver SHALL call `media_player.unjoin` for all other members when the player leads the group, so that it keeps its playback. When the player follows a leader, the driver SHALL call it only for the player.

#### Scenario: Leader

- **GIVEN** a group of the living room, which leads, the kitchen and the bedroom
- **WHEN** a Remote sends `set_group` with an empty list for `media_player.living_room`
- **THEN** the driver calls `media_player.unjoin` for the kitchen and the bedroom, and not for the living room

#### Scenario: Follower

- **GIVEN** the same group
- **WHEN** a Remote sends `set_group` with an empty list for `media_player.kitchen`
- **THEN** the driver calls `media_player.unjoin` for the kitchen only

### Requirement: The group volume is that of the loudest member

A media player with the feature `group_volume` SHALL have the attribute `group_volume` with the highest volume of the members that are switched on, and one with `group_mute` the attribute `group_muted`, which is true if all members that report a
mute state are muted. Members without a volume SHALL be left out; when no member has one, `group_volume` SHALL be left out. For a player that is not grouped, both SHALL be its own.

#### Scenario: Two levels

- **GIVEN** a group of the living room with the volume 40 and the kitchen with 20, only the kitchen muted
- **WHEN** a Remote asks for the entity states
- **THEN** both players have the `group_volume` 40 and `group_muted` false, and each its own `volume` and `muted`

#### Scenario: Player alone

- **GIVEN** `media_player.bedroom` with the volume 30, not grouped
- **WHEN** a Remote asks for the entity states
- **THEN** the media player has the `group_volume` 30

### Requirement: A change of the group volume keeps the balance

For `group_volume` the driver SHALL call `media_player.volume_set` for each member that is switched on. Above the group volume every member SHALL move towards 100 in proportion, below it towards 0. The driver SHALL calculate from the levels before the first change until the
members change, or one of them reports another level than it was given. When no member has a volume, the command SHALL be answered with 400.

#### Scenario: Down

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume` with 20
- **THEN** the driver sets the volumes 20 and 10

#### Scenario: Down and up again

- **GIVEN** a group with the volumes 8 and 4
- **WHEN** a Remote sends `group_volume` with 0, and then with 8
- **THEN** the volumes are 8 and 4 again

#### Scenario: Up to the end

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume` with 100
- **THEN** the driver sets the volume 100 for both

### Requirement: The group volume is stepped from the level that was set last

For `group_volume_up` and `group_volume_down` the driver SHALL change the group volume by 1 below 10 and above 90, by 2 below 30 and above 70, and by 3 between. It SHALL step from the level it has set last, for 2 seconds also when a member still
reports an older one. A member that can only be stepped SHALL get `media_player.volume_up` or `volume_down`.

#### Scenario: Two presses

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume_up` twice, before Home Assistant has reported a new volume
- **THEN** the group volume that is set last is 46

### Requirement: A held volume key does not queue calls

While the calls for a level of a group are not answered, the driver SHALL keep only the newest level that comes, and send it afterwards. It SHALL wait at most 10 seconds for the answers.

#### Scenario: Slow player

- **GIVEN** a member whose calls are answered after one second
- **WHEN** a Remote sends ten levels in that second
- **THEN** the driver sends the first level and the last

### Requirement: The group is muted as a whole

For `group_mute` and `group_unmute` the driver SHALL call `media_player.volume_mute` for each member with the value 8 in `supported_features`. For `group_mute_toggle` it SHALL unmute them if `group_muted` is true, and mute them otherwise. When no
member can be muted, the command SHALL be answered with 400.

#### Scenario: One of two is muted

- **GIVEN** a group of the living room and the kitchen, only the kitchen muted
- **WHEN** a Remote sends `group_mute_toggle`
- **THEN** the driver mutes both

### Requirement: The transfer sources are the players with a playback of their own

A media player with the feature `transfer_playback` SHALL have the attribute `transfer_sources` with the other players of its integration that play, buffer or are paused and have an `active_queue`, sorted by name. A player that follows the
leader of a group SHALL be left out.

#### Scenario: Group that plays

- **GIVEN** the living room plays and leads a group with the kitchen, and the bedroom is idle
- **WHEN** a Remote asks for the entity states
- **THEN** `media_player.bedroom` has the living room as its only transfer source

#### Scenario: Leader of the own group

- **GIVEN** the same group
- **WHEN** a Remote asks for the entity states
- **THEN** `media_player.kitchen` has the living room as a transfer source

### Requirement: A transfer moves the queue to the player

For `transfer_playback` the driver SHALL call `music_assistant.transfer_queue` for the player with the source as `source_player`, and without `auto_play`. A source that follows the leader of a group SHALL stand for its leader. Without a source the driver SHALL take the
first of the transfer sources that plays, and answer with 400 if none does. A source that is not known SHALL be refused with 404, and the player itself as the source with 400.

#### Scenario: Given source

- **WHEN** a Remote sends `transfer_playback` with the source `media_player.living_room` for `media_player.kitchen`
- **THEN** the driver calls `music_assistant.transfer_queue` for `media_player.kitchen` with the `source_player` `media_player.living_room`

#### Scenario: No source, and nothing plays

- **GIVEN** no other player plays
- **WHEN** a Remote sends `transfer_playback` without a source
- **THEN** the command is answered with 400, and the driver calls no service

## MODIFIED Requirements

### Requirement: No other feature is listed

The driver SHALL list no feature beyond those of the three requirements before, those for groups and
the playback transfer, and the seven that are always listed. It SHALL NOT list `toggle`,
`mute_toggle`, `fast_forward`, `rewind`, or a feature for navigation, digits, menus, colour buttons
or channels.

#### Scenario: Player that can be grouped

- **GIVEN** `media_player.kitchen_speaker` of the integration `sonos` with `supported_features` 524288, grouping
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the feature `grouping` and the seven features that are always listed, and no other
