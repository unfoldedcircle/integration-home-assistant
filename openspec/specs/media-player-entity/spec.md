# media-player-entity Specification

## Purpose

A media player of Home Assistant is offered to a Remote as an entity of the type media player.
This capability defines its device class and features, how its state, volume, media information,
image and media position are taken from Home Assistant, and which Home Assistant service each
command of a Remote calls. Which entities are offered, their identifier and name, and to whom a
change is reported are defined by `entity-catalog`; the service call itself by
`home-assistant-connection`; browsing and searching media by `media-browsing`.

## Requirements

### Requirement: A Home Assistant media player is offered as a media player without options

An entity of the domain `media_player` SHALL be offered as a media player. It SHALL have no
options: no number of volume steps and no simple commands. Its device class, features and
attributes are defined by the following requirements.

#### Scenario: Media player of Home Assistant

- **GIVEN** Home Assistant has the entity `media_player.living_room`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the media player `media_player.living_room`, without options

### Requirement: The device class of a media player is taken over for five classes

The driver SHALL give the media player the device class `receiver`, `set_top_box`, `speaker`,
`streaming_box` or `tv` when the attribute `device_class` of the Home Assistant entity has that
value. With another value or without the attribute, the media player SHALL have no device class.

#### Scenario: Speaker

- **GIVEN** `media_player.kitchen_speaker` has the device class `speaker` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the device class `speaker`

#### Scenario: Class without a counterpart

- **GIVEN** `media_player.cinema` has the device class `projector` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has no device class

### Requirement: Seven media features are always listed

Every media player SHALL have the features `media_duration`, `media_position`, `media_title`,
`media_artist`, `media_album`, `media_image_url` and `media_type`, whatever Home Assistant says
the player supports.

#### Scenario: Player that supports nothing

- **GIVEN** `media_player.living_room` with `supported_features` 0
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has exactly these seven features

#### Scenario: Position without seeking

- **GIVEN** `media_player.living_room` with `supported_features` 4097, pause and stop
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has `media_duration` and `media_position`, and not `seek`

### Requirement: Power and volume features follow what the player supports

The driver SHALL read the attribute `supported_features` of the Home Assistant entity as a set of
bits. It SHALL list `on_off` for the value 128 or 256, `volume` for 4, `volume_up_down` for 1024,
and both `mute` and `unmute` for 8. A player without that attribute, or with one that is not a
whole number, SHALL get no feature from it.

#### Scenario: Player that can only be switched on

- **GIVEN** `media_player.living_room` with `supported_features` 128
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the feature `on_off`

#### Scenario: Mute

- **GIVEN** `media_player.living_room` with `supported_features` 8
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the features `mute` and `unmute`, and not `mute_toggle`

#### Scenario: Attribute that is no number

- **GIVEN** `media_player.living_room` whose `supported_features` is a text
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has only the seven features that are always listed

### Requirement: Playback features follow what the player supports

From `supported_features` the driver SHALL list `play_pause` for the value 1 or 16384, `stop` for
4096, `next` for 32, `previous` for 16, `seek` for 2, `repeat` for 262144 and `shuffle` for 32768.

#### Scenario: Play, pause and volume

- **GIVEN** `media_player.living_room` with `supported_features` 16389: pause, volume set and play
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has `play_pause` and `volume`, and neither `on_off` nor `stop`

### Requirement: Source, sound mode and media features follow what the player supports

From `supported_features` the driver SHALL list `select_source` for the value 2048,
`select_sound_mode` for 65536, `play_media` for 512, `play_media_action` for 2097152,
`clear_playlist` for 8192, `browse_media` for 131072, and both `search_media` and
`search_media_classes` for 4194304. Browsing and searching are defined by `media-browsing`.

#### Scenario: Player with a media library

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 4325888: play media, browse media and search media
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has `play_media`, `browse_media`, `search_media` and `search_media_classes`, and not `play_media_action`

### Requirement: No other feature is listed

The driver SHALL list no feature beyond those of the three requirements before, those for groups and
the playback transfer, and the seven that are always listed. It SHALL NOT list `toggle`,
`mute_toggle`, `fast_forward`, `rewind`, or a feature for navigation, digits, menus, colour buttons
or channels.

#### Scenario: Player that can be grouped

- **GIVEN** `media_player.kitchen_speaker` of the integration `sonos` with `supported_features` 524288, grouping
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the feature `grouping` and the seven features that are always listed, and no other

### Requirement: The play actions are listed with the entity

In the answers to a request for the available entities and for the entity states, a media player
with the feature `play_media_action` SHALL have the attribute `play_media_action` with the
values `PLAY_NOW`, `PLAY_NEXT`, `ADD_TO_QUEUE` and `replace`.

#### Scenario: Player that can enqueue

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 2097664: play media and enqueue
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has the attribute `play_media_action` with the four actions

### Requirement: The media classes for a search are listed with the entity

In the answers to a request for the available entities and for the entity states, a media player
with the feature `search_media_classes` SHALL have the attribute `search_media_classes` with
`album`, `app`, `artist`, `channel`, `composer`, `directory`, `episode`, `game`, `genre`,
`image`, `movie`, `music`, `playlist`, `podcast`, `season`, `track`, `tv_show`, `url` and
`video`. The list is the same for every player.

#### Scenario: Player that can search

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 4194304, search media
- **WHEN** a Remote asks for the entity states
- **THEN** the media player has the attribute `search_media_classes` with the nineteen classes

### Requirement: The state of a media player follows its state in Home Assistant

The state SHALL be `PLAYING` for the Home Assistant state `playing`, `PAUSED` for `paused`,
`STANDBY` for `standby`, `BUFFERING` for `buffering`, `ON` for `on` and for `idle`, `OFF` for
`off`, `UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`.

#### Scenario: Idle player

- **WHEN** `media_player.living_room` is `idle` in Home Assistant
- **THEN** the media player has the state `ON`

#### Scenario: Buffering

- **WHEN** `media_player.living_room` is `buffering` in Home Assistant
- **THEN** the media player has the state `BUFFERING`

### Requirement: A media player with another state is not offered and not reported

A media player SHALL be left out of the available entities and the entity states, and its change
SHALL NOT be reported, while Home Assistant gives it a state other than those of the requirement
before.

#### Scenario: State the driver does not know

- **GIVEN** `media_player.living_room` has the state `recording` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the answer does not hold `media_player.living_room`

### Requirement: Volume and mute are taken from Home Assistant

When Home Assistant gives `volume_level`, a number from 0 to 1, the media player SHALL have
`volume` with a hundred times that value, rounded to a whole number. When Home Assistant gives
`is_volume_muted`, the media player SHALL have `muted` with that value. Without the attribute of
Home Assistant, the media player SHALL NOT have the attribute.

#### Scenario: Half volume

- **WHEN** `media_player.living_room` is playing with `volume_level` 0.5 and `is_volume_muted` false
- **THEN** the media player has the volume 50 and `muted` false

### Requirement: Media information is passed on, and cleared when Home Assistant gives none

The media player SHALL have `media_title`, `media_artist`, `media_playlist`, `media_duration` and
`media_position` with the value of the attribute of the same name in Home Assistant,
`media_album` with that of `media_album_name`, `media_type` with a text `media_content_type`, and
`media_id` with a `media_content_id` of at most 2048 characters. Each SHALL be `null` when Home
Assistant does not give the attribute, so that a Remote does not keep the information of the
media before.

#### Scenario: Playing a track

- **WHEN** `media_player.living_room` is playing with `media_title` "Test Song" and `media_artist` "Test Artist"
- **THEN** the media player has the title "Test Song" and the artist "Test Artist"

#### Scenario: Content identifier

- **WHEN** `media_player.living_room` is playing with `media_content_id` "spotify:track:42" in Home Assistant
- **THEN** the media player has the `media_id` "spotify:track:42"

#### Scenario: Duration and position

- **WHEN** Home Assistant reports `media_player.living_room` as playing with `media_duration` 43.544 and `media_position` 0.962
- **THEN** the Remote gets a change with `media_duration` 43.544 and `media_position` 0.962

#### Scenario: Idle player without media

- **WHEN** `media_player.living_room` is `idle` and Home Assistant gives no media attributes
- **THEN** `media_title`, `media_duration`, `media_position`, `media_type` and `media_image_url` of the media player are `null`

### Requirement: Repeat, shuffle, source and sound mode are taken from Home Assistant

When Home Assistant gives `repeat`, the media player SHALL have `repeat` with that value in upper
case: `OFF`, `ALL` or `ONE`. It SHALL have `shuffle`, `source`, `source_list`, `sound_mode` and
`sound_mode_list` with the value of the attribute of the same name. Without the attribute of
Home Assistant, the media player SHALL NOT have the attribute.

#### Scenario: Repeat one

- **WHEN** `media_player.kitchen_speaker` has `repeat` `one` and `shuffle` true in Home Assistant
- **THEN** the media player has `repeat` `ONE` and `shuffle` true

#### Scenario: Sources

- **WHEN** `media_player.living_room` has `source` "HDMI 1" and a `source_list` of "HDMI 1" and "Tuner"
- **THEN** the media player has the source "HDMI 1" and the same list of sources

### Requirement: The image of the media is an address a Remote can load

The media player SHALL have `media_image_url` from the attribute `entity_picture` of Home
Assistant. A value that starts with `http` SHALL be passed on. A value that starts with `/`
SHALL get the address of the Home Assistant server in front: `http` for a connection with `ws`,
`https` for `wss`, the host and the port, which is 80 or 443 when the configured address names
none. Without the attribute, and with any other value, it SHALL be `null`.

#### Scenario: Image of Home Assistant

- **GIVEN** the driver is configured with `ws://ha.example.com:8123/api/websocket`
- **WHEN** `media_player.living_room` has the `entity_picture` `/api/media_player_proxy/media_player.living_room?token=abc&cache=1`
- **THEN** its image URL is `http://ha.example.com:8123/api/media_player_proxy/media_player.living_room?token=abc&cache=1`

#### Scenario: Secure connection without a port

- **GIVEN** the driver is configured with `wss://ha.example.com/api/websocket`
- **WHEN** `media_player.living_room` has the `entity_picture` `/local/cover.png`
- **THEN** its image URL is `https://ha.example.com:443/local/cover.png`

#### Scenario: Image of another server

- **WHEN** `media_player.living_room` has the `entity_picture` `https://images.example.com/cover.jpg`
- **THEN** its image URL is `https://images.example.com/cover.jpg`

### Requirement: The time of the media position is given on the clock of the driver's host

`media_position_updated_at` of Home Assistant is on the clock of its server. When it is a
date-time and the driver knows the difference of the two clocks, the media player SHALL have
`media_position_updated_at` as that time plus the difference, but never later than the current
time, in UTC with milliseconds. This SHALL hold for a change and for the answers to a request for
the available entities and the entity states.

#### Scenario: Clock of the server 60 seconds behind

- **GIVEN** the driver learned that the clock of the Home Assistant server is 60 seconds behind its own
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:31:00.123Z`

#### Scenario: Time that would lie in the future

- **GIVEN** the two clocks agree, and the time of the driver's host is `2026-12-15T07:30:01Z`
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:30+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:01.000Z`

### Requirement: The clock difference is learned from the events of Home Assistant

For each state change event of Home Assistant that carries `time_fired`, of any entity, the
driver SHALL note the time of its arrival minus `time_fired`. The clock difference SHALL be the
smallest of the values of the last 32 such events: an event arrives right after it was fired, so
the smallest value is the nearest to the true difference.

#### Scenario: Event that arrived late

- **GIVEN** three events that arrived 5 seconds, 20 milliseconds and 3 seconds after their `time_fired`
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:00.020Z`

#### Scenario: Clock of the server that was set

- **GIVEN** one event that arrived at its `time_fired`, and after it 32 events that arrived 10 seconds after theirs
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:40:05+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:40:15.000Z`

### Requirement: Without a known clock difference the time is passed on unchanged

Until the driver has received an event with `time_fired`, it SHALL pass on the value of
`media_position_updated_at` as Home Assistant gives it. A value that is not a date-time SHALL
always be passed on unchanged, and without the attribute of Home Assistant the value SHALL be
`null`.

#### Scenario: Before the first event

- **GIVEN** the driver has not received a state change event yet
- **WHEN** a Remote asks for the entity states, and Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`

#### Scenario: Events without a time

- **GIVEN** the driver has received only events without `time_fired`
- **WHEN** Home Assistant reports a new media position of `media_player.living_room`
- **THEN** the Remote gets `media_position_updated_at` as Home Assistant gave it

### Requirement: A converted time is repeated unchanged

Home Assistant repeats `media_position_updated_at` with every state change of a player until the
position is read again. While the value of Home Assistant for a media player is the one the
driver converted last for it, the driver SHALL give the same converted value, also when the
clock difference has changed since.

#### Scenario: Volume changed while playing

- **GIVEN** the driver converted the `media_position_updated_at` of `media_player.living_room`, and learned another clock difference afterwards
- **WHEN** the volume of the player changes and Home Assistant repeats the same `media_position_updated_at`
- **THEN** the Remote gets the same `media_position_updated_at` as before

### Requirement: A change of a media player is reported with its state and attributes

For a state change that Home Assistant reports for a media player, the driver SHALL report a
change of the media player with its new state and the attributes for volume, mute, media
information, image, media position, repeat, shuffle, source and sound mode as this capability
defines them. The answers to a request for the available entities and for the entity states
SHALL hold the same attributes.

#### Scenario: Next track

- **GIVEN** `media_player.living_room` is playing
- **WHEN** the next track starts and Home Assistant reports a new `media_title`
- **THEN** the Remote gets a change of `media_player.living_room` with the new title

### Requirement: The power commands call turn_on, turn_off and toggle

For the command `on` the driver SHALL call the service `turn_on` of the media player, for `off`
the service `turn_off` and for `toggle` the service `toggle`, each without service data.

#### Scenario: Switching off

- **WHEN** a Remote sends the command `off` for `media_player.living_room`
- **THEN** the driver calls the service `turn_off` for `media_player.living_room`, without service data

### Requirement: The playback commands call the media services

The driver SHALL call the service `media_play_pause` for the command `play_pause`, `media_stop`
for `stop`, `media_previous_track` for `previous`, `media_next_track` for `next` and
`clear_playlist` for `clear_playlist`, each without service data.

#### Scenario: Next track

- **WHEN** a Remote sends the command `next` for `media_player.living_room`
- **THEN** the driver calls the service `media_next_track` for `media_player.living_room`

### Requirement: The command seek sends the position in seconds

For the command `seek` with a parameter `media_position` that is a whole number of seconds, not
below 0, the driver SHALL call the service `media_seek` with that value as `seek_position`.
Without parameters or without such a `media_position`, the command SHALL be answered with the
result code 400 `BAD_REQUEST`, and no service SHALL be called.

#### Scenario: Seeking

- **WHEN** a Remote sends the command `seek` for `media_player.living_room` with the media position 90
- **THEN** the driver calls `media_seek` with the service data `seek_position` 90

#### Scenario: Seek without a position

- **WHEN** a Remote sends the command `seek` for `media_player.living_room` without parameters
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: The volume commands call the volume services

For the command `volume` with a parameter `volume` that is a whole number from 0 to 100, the
driver SHALL call the service `volume_set` with a hundredth of it as `volume_level`. Without
parameters or with another `volume`, the command SHALL be answered with the result code 400
`BAD_REQUEST`, and no service SHALL be called. For `volume_up` and `volume_down` it SHALL call
the services of the same name, without service data.

#### Scenario: Volume 50

- **WHEN** a Remote sends the command `volume` for `media_player.living_room` with the volume 50
- **THEN** the driver calls `volume_set` with the service data `volume_level` 0.5

#### Scenario: Volume out of range

- **WHEN** a Remote sends the command `volume` for `media_player.living_room` with the volume 101
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Louder

- **WHEN** a Remote sends the command `volume_up` for `media_player.living_room`
- **THEN** the driver calls the service `volume_up`, without service data

### Requirement: The commands mute and unmute call volume_mute

For the command `mute` the driver SHALL call the service `volume_mute` with the service data
`is_volume_muted` true, and for `unmute` the same service with `is_volume_muted` false.

#### Scenario: Muting

- **WHEN** a Remote sends the command `mute` for `media_player.living_room`
- **THEN** the driver calls `volume_mute` with the service data `is_volume_muted` true

### Requirement: The commands repeat and shuffle call repeat_set and shuffle_set

For the command `repeat` with a text parameter `repeat`, the driver SHALL call the service
`repeat_set` with that value in lower case as `repeat`. For the command `shuffle` with a parameter
`shuffle` that is true or false, it SHALL call `shuffle_set` with that value as `shuffle`.
Without parameters or without such a parameter, the command SHALL be answered with the result
code 400 `BAD_REQUEST`, and no service SHALL be called.

#### Scenario: Repeat all

- **WHEN** a Remote sends the command `repeat` for `media_player.kitchen_speaker` with the repeat mode `ALL`
- **THEN** the driver calls `repeat_set` with the service data `repeat` `all`

#### Scenario: Shuffle that is no switch

- **WHEN** a Remote sends the command `shuffle` for `media_player.kitchen_speaker` with the shuffle value "on"
- **THEN** the command is answered with 400 `BAD_REQUEST`

### Requirement: The commands for source and sound mode call the select services

For the command `select_source` with a text parameter `source`, the driver SHALL call the service
`select_source` with that value as `source`. For `select_sound_mode` with a text parameter
`mode`, it SHALL call `select_sound_mode` with that value as `sound_mode`. Without parameters or
without such a parameter, the command SHALL be answered with the result code 400 `BAD_REQUEST`,
and no service SHALL be called.

#### Scenario: Source

- **WHEN** a Remote sends the command `select_source` for `media_player.living_room` with the source "HDMI 1"
- **THEN** the driver calls `select_source` with the service data `source` "HDMI 1"

#### Scenario: Sound mode

- **WHEN** a Remote sends the command `select_sound_mode` for `media_player.living_room` with the mode "Stereo"
- **THEN** the driver calls `select_sound_mode` with the service data `sound_mode` "Stereo"

### Requirement: The command play_media calls play_media with the media identifier and type

For the command `play_media` with the text parameters `media_id` and `media_type`, the driver
SHALL call the service `play_media` with `media_id` as `media_content_id` and `media_type` as
`media_content_type`. Without parameters or without a text `media_id`, the command SHALL be
answered with the result code 400 `BAD_REQUEST`, and no service SHALL be called. Where the
identifier and the type of a media item come from is defined by `media-browsing`.

#### Scenario: Playing an album

- **WHEN** a Remote sends the command `play_media` for `media_player.kitchen_speaker` with the media identifier "42" and the media type "album"
- **THEN** the driver calls `play_media` with the service data `media_content_id` "42" and `media_content_type` "album", and no `enqueue`

#### Scenario: No media identifier

- **WHEN** a Remote sends the command `play_media` for `media_player.kitchen_speaker` with only a media type
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: A play_media command without a media type is sent with an empty type

For a command `play_media` without a text `media_type`, the driver SHALL send
`media_content_type` as an empty text and write a warning to its log. Home Assistant refuses a
call without the type and accepts an empty one. A media item of a browse answer can have an
empty type, which a Remote may leave out in the command.

#### Scenario: No media type

- **WHEN** a Remote sends the command `play_media` for `media_player.kitchen_speaker` with the media identifier "42" and no media type
- **THEN** the driver calls `play_media` with the service data `media_content_id` "42" and an empty `media_content_type`

### Requirement: The action of play_media is sent as enqueue

A parameter `action` of the command `play_media` SHALL be sent as `enqueue` in the service data:
`play` for `PLAY_NOW`, `next` for `PLAY_NEXT`, `add` for `ADD_TO_QUEUE` and `replace` for
`replace`. Without `action`, the driver SHALL read the parameter `play_media_action` in the same
way, the name earlier versions used. Without both, the service data SHALL have no `enqueue`.

#### Scenario: Play next

- **WHEN** a Remote sends `play_media` for `media_player.kitchen_speaker` with the media identifier "42", the media type "album" and the action `PLAY_NEXT`
- **THEN** the service data of `play_media` holds `enqueue` `next`

#### Scenario: Earlier parameter name

- **WHEN** a Remote sends the same command with `play_media_action` `PLAY_NEXT` instead of `action`
- **THEN** the service data of `play_media` holds `enqueue` `next`

### Requirement: Commands without a Home Assistant service are rejected

The driver SHALL answer every command that the requirements before do not name with the result
code 400 `BAD_REQUEST`, and SHALL call no service: `fast_forward`, `rewind`, `mute_toggle` and
`stop_send`, the commands of the Integration API for navigation, digits, menus, colour buttons,
channels, recording and the like, and a command the Integration API does not have.

#### Scenario: Mute toggle

- **WHEN** a Remote sends the command `mute_toggle` for `media_player.living_room`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Cursor key

- **WHEN** a Remote sends the command `cursor_up` for `media_player.living_room`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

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
