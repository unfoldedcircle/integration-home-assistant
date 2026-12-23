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

The driver SHALL list no feature beyond those of the three requirements before and the seven
that are always listed. It SHALL NOT list `toggle`, `mute_toggle`, `fast_forward`, `rewind`, a
feature for navigation, digits, menus, colour buttons or channels, or a feature for groups of
players.

#### Scenario: Player that can be grouped

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 524288, grouping
- **WHEN** a Remote asks for the available entities
- **THEN** the media player has only the seven features that are always listed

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
