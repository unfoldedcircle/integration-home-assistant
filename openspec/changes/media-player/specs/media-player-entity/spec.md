# media-player-entity Specification Delta

## ADDED Requirements

### Requirement: A number instead of a text is passed on as text

When Home Assistant gives a number for an attribute of a media player that is a text, or as an entry of its list of sources or sound modes, the media player SHALL have it as text. The driver SHALL log a warning
with the entity and the attribute, once for each of them while it runs, and SHALL NOT log the value.

#### Scenario: Title that is a number

- **WHEN** Home Assistant reports `media_player.living_room` with the `media_title` 1984 as a number
- **THEN** the media player has the title "1984", and the log has one warning

#### Scenario: Source that is a number

- **WHEN** Home Assistant gives `media_player.living_room` the `source_list` with "TV" and the number 1
- **THEN** the media player has the sources "TV" and "1"

### Requirement: Changed features are told at once

When the features of a media player change in Home Assistant, the driver SHALL send its new definition to each awake Remote as `entity-catalog` defines, together with the change of its attributes.

#### Scenario: Playback stops

- **GIVEN** a Remote got `media_player.living_room` with the features `play_pause` and `volume`
- **WHEN** playback stops, and the player then supports only `select_source` in Home Assistant
- **THEN** the Remote gets the new state, and the definition with the new features

## MODIFIED Requirements

### Requirement: A play_media command without a media type is sent with an empty type

For a command `play_media` with no `media_type` or with `null`, the driver SHALL send
`media_content_type` as an empty text and write a warning to its log. An empty `media_type` SHALL be sent as it is. Home Assistant refuses a
call without the type and accepts an empty one. A media item of a browse answer can have an
empty type, which a Remote may leave out in the command.

#### Scenario: No media type

- **WHEN** a Remote sends the command `play_media` for `media_player.kitchen_speaker` with the media identifier "42" and no media type
- **THEN** the driver calls `play_media` with the service data `media_content_id` "42" and an empty `media_content_type`

### Requirement: The play actions are listed with the entity

In the answer to a request for the entity states, a media player
with the feature `play_media_action` SHALL have the attribute `play_media_action` with the
values `PLAY_NOW`, `PLAY_NEXT`, `ADD_TO_QUEUE` and `replace`.

#### Scenario: Player that can enqueue

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 2097664: play media and enqueue
- **WHEN** a Remote asks for the entity states
- **THEN** the media player has the attribute `play_media_action` with the four actions

### Requirement: The media classes for a search are listed with the entity

In the answer to a request for the entity states, a media player
with the feature `search_media_classes` SHALL have the attribute `search_media_classes` with
`album`, `app`, `artist`, `channel`, `composer`, `directory`, `episode`, `game`, `genre`,
`image`, `movie`, `music`, `playlist`, `podcast`, `season`, `track`, `tv_show`, `url` and
`video`. The list is the same for every player.

#### Scenario: Player that can search

- **GIVEN** `media_player.kitchen_speaker` with `supported_features` 4194304, search media
- **WHEN** a Remote asks for the entity states
- **THEN** the media player has the attribute `search_media_classes` with the nineteen classes

### Requirement: Media information is passed on, and cleared when Home Assistant gives none

The media player SHALL have `media_title`, `media_artist` and `media_playlist` with the value of the attribute of the same name in Home Assistant, `media_duration` and
`media_position` with that value in whole seconds,
`media_album` with that of `media_album_name`, `media_type` with `media_content_type`, and
`media_id` with a `media_content_id` of at most 2048 characters. Each SHALL be `null` when Home
Assistant does not give the attribute.

#### Scenario: Playing a track

- **WHEN** `media_player.living_room` is playing with `media_title` "Test Song" and `media_artist` "Test Artist"
- **THEN** the media player has the title "Test Song" and the artist "Test Artist"

#### Scenario: Content identifier

- **WHEN** `media_player.living_room` is playing with `media_content_id` "spotify:track:42" in Home Assistant
- **THEN** the media player has the `media_id` "spotify:track:42"

#### Scenario: Duration and position

- **WHEN** Home Assistant reports `media_player.living_room` as playing with `media_duration` 43.544 and `media_position` 0.962
- **THEN** the Remote gets a change with `media_duration` 44 and `media_position` 1

#### Scenario: Idle player without media

- **WHEN** `media_player.living_room` is `idle` and Home Assistant gives no media attributes
- **THEN** `media_title`, `media_duration`, `media_position`, `media_type` and `media_image_url` of the media player are `null`

### Requirement: The time of the media position is given on the clock of the driver's host

`media_position_updated_at` of Home Assistant is on the clock of its server. When it is a
date-time and the driver knows the difference of the two clocks, the media player SHALL have
`media_position_updated_at` as that time plus the difference, but never later than the current
time, in UTC with milliseconds. This SHALL hold for a change and for the entity states.

#### Scenario: Clock of the server 60 seconds behind

- **GIVEN** the driver learned that the clock of the Home Assistant server is 60 seconds behind its own
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:31:00.123Z`

#### Scenario: Time that would lie in the future

- **GIVEN** the two clocks agree, and the time of the driver's host is `2026-12-15T07:30:01Z`
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:30+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:01.000Z`

### Requirement: Without a known clock difference the time is passed on unchanged

Until the driver has received an event with `time_fired`, it SHALL pass on the value of
`media_position_updated_at` as Home Assistant gives it. A value that is not a date-time SHALL
always be passed on unchanged, and without the attribute of Home Assistant the value SHALL be the time the driver got the
position. Without a position it SHALL be `null`.

#### Scenario: Before the first event

- **GIVEN** the driver has not received a state change event yet
- **WHEN** a Remote asks for the entity states, and Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:00.123456+00:00`

#### Scenario: Events without a time

- **GIVEN** the driver has received only events without `time_fired`
- **WHEN** Home Assistant reports a new media position of `media_player.living_room`
- **THEN** the Remote gets `media_position_updated_at` as Home Assistant gave it

#### Scenario: Position without a time

- **WHEN** Home Assistant gives `media_position` 12 for `media_player.living_room` and no `media_position_updated_at`
- **THEN** the Remote gets the position 12 with the current time of the driver's host

#### Scenario: Time without a position

- **WHEN** Home Assistant gives `media_position_updated_at` for `media_player.living_room` and no `media_position`
- **THEN** `media_position` and `media_position_updated_at` of the media player are `null`

### Requirement: A change of a media player is reported with its state and attributes

For a state change that Home Assistant reports for a media player, the driver SHALL report
what changed of its state and the attributes for volume, mute, media
information, image, media position, repeat, shuffle, source and sound mode as this capability
defines them. The answer to a request for the entity states SHALL hold these attributes, with the last values as `entity-catalog` defines.

#### Scenario: Next track

- **GIVEN** `media_player.living_room` is playing
- **WHEN** the next track starts and Home Assistant reports a new `media_title`
- **THEN** the Remote gets a change of `media_player.living_room` with the new title

### Requirement: The commands repeat and shuffle call repeat_set and shuffle_set

For the command `repeat` with a parameter `repeat` that is `OFF`, `ALL` or `ONE`, the driver SHALL call the service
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

### Requirement: The action of play_media is sent as enqueue

A parameter `action` of the command `play_media` SHALL be sent as `enqueue` in the service data:
`play` for `PLAY_NOW`, `next` for `PLAY_NEXT`, `add` for `ADD_TO_QUEUE` and `replace` for
`replace`. Another action SHALL be sent as `play`. Without `action` the service data SHALL have no
`enqueue`; the parameter `play_media_action`, its name in earlier versions, SHALL NOT be read.

#### Scenario: Play next

- **WHEN** a Remote sends `play_media` for `media_player.kitchen_speaker` with the media identifier "42", the media type "album" and the action `PLAY_NEXT`
- **THEN** the service data of `play_media` holds `enqueue` `next`

#### Scenario: Earlier parameter name

- **WHEN** a Remote sends the same command with `play_media_action` `PLAY_NEXT` instead of `action`
- **THEN** the service data of `play_media` holds no `enqueue`

### Requirement: Commands without a Home Assistant service are rejected

The driver SHALL answer every command that the requirements before do not name with the result
code 501 `NOT_IMPLEMENTED`, and SHALL call no service: `fast_forward`, `rewind`, `mute_toggle` and
`stop_send`, the commands of the Integration API for navigation, digits, menus, colour buttons,
channels, recording and the like, and a command the Integration API does not have.

#### Scenario: Mute toggle

- **WHEN** a Remote sends the command `mute_toggle` for `media_player.living_room`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

#### Scenario: Cursor key

- **WHEN** a Remote sends the command `cursor_up` for `media_player.living_room`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
