# cover-entity Specification

## Purpose

A cover of the Remote is something that opens and closes, such as a blind, a curtain or a garage
door. This capability defines how a Home Assistant cover becomes a cover entity: its features and
device class, the state and the positions it reports, and the Home Assistant service each command
calls. Which entities are offered, their identifier and their name are defined by
`entity-catalog`, the service call itself by `home-assistant-connection`.

## Requirements

### Requirement: A Home Assistant cover is offered as a cover without options

An entity of the domain `cover` SHALL be offered as a cover. It SHALL have no options. Its
features, its device class and its attributes are defined by the following requirements.

#### Scenario: Cover of Home Assistant

- **GIVEN** Home Assistant has the entity `cover.living_room_blind`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the cover `cover.living_room_blind`, without options

### Requirement: The features of a cover follow what the Home Assistant cover supports

The driver SHALL read the attribute `supported_features` of the Home Assistant entity as a set of
bits and list the feature `open` for the value 1, `close` for 2, `stop` for 8 and `position` for
4. A cover without that attribute, or with one that is not a whole number, SHALL list no feature.
The driver SHALL list no tilt feature.

#### Scenario: Cover that opens, closes and stops

- **GIVEN** `cover.garage_door` has `supported_features` 11 in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the cover lists the features `open`, `close` and `stop`, and not `position`

#### Scenario: Cover with a position and tilt

- **GIVEN** `cover.living_room_blind` has `supported_features` 255 in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the cover lists the features `open`, `close`, `stop` and `position`, and no tilt feature

#### Scenario: No supported features

- **GIVEN** `cover.old_awning` has no attribute `supported_features`
- **WHEN** a Remote asks for the available entities
- **THEN** the cover is offered with an empty list of features

### Requirement: The device class of a cover is taken over for seven classes

The driver SHALL give the cover the device class `blind`, `curtain`, `door`, `garage`, `gate`,
`shade` or `window` when the attribute `device_class` of the Home Assistant entity has that
value. With another value or without the attribute, the cover SHALL have no device class.

#### Scenario: Garage door

- **GIVEN** `cover.garage_door` has the device class `garage` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the cover has the device class `garage`

#### Scenario: Device class the driver does not pass on

- **GIVEN** `cover.old_awning` has the device class `awning` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the cover has no device class

### Requirement: The state of a cover is the Home Assistant state in upper case

The attribute `state` SHALL be `OPEN` for the Home Assistant state `open`, `OPENING` for
`opening`, `CLOSED` for `closed`, `CLOSING` for `closing`, `UNAVAILABLE` for `unavailable` and
`UNKNOWN` for `unknown`.

#### Scenario: Cover that is closing

- **GIVEN** `cover.living_room_blind` has the state `closing` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `cover.living_room_blind` is `CLOSING`

#### Scenario: Unknown state

- **GIVEN** `cover.garage_door` has the state `unknown` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `cover.garage_door` is `UNKNOWN`

### Requirement: The position of a cover is the current position of Home Assistant

When the Home Assistant entity has the attribute `current_position` with a whole number from 0
to 100, the cover SHALL have the attribute `position` with that number, unchanged: 0 is closed and
100 is open on both sides. With another value or without the attribute, the cover SHALL have no
attribute `position`.

#### Scenario: Blind three quarters open

- **GIVEN** `cover.living_room_blind` has `current_position` 75 in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `position` of the cover is 75

#### Scenario: Position out of range

- **GIVEN** `cover.living_room_blind` has `current_position` 150 in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the cover has the attribute `state` and no attribute `position`

### Requirement: The tilt position of a cover is reported

When the Home Assistant entity has the attribute `current_tilt_position` with a whole number
from 0 to 100, the cover SHALL have the attribute `tilt_position` with that number, unchanged.
With another value or without the attribute, the cover SHALL have no attribute `tilt_position`.

#### Scenario: Tilted blind

- **GIVEN** `cover.living_room_blind` has `current_position` 80 and `current_tilt_position` 60 in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the cover has the attributes `position` 80 and `tilt_position` 60

### Requirement: A change of a cover is reported with its state and positions

When the entity changes in Home Assistant, the driver SHALL report a change with the attribute
`state`, and with `position` and `tilt_position` where the cover has them, by the mappings above.
A change to a state that cannot be converted SHALL NOT be reported.

#### Scenario: Blind starts to open

- **GIVEN** a Remote that is awake and subscribed to `cover.living_room_blind`
- **WHEN** the blind starts to open in Home Assistant, at the position 20
- **THEN** the Remote gets a change with the attributes `state` `OPENING` and `position` 20

### Requirement: Open, close and stop call the cover services

The command `open` SHALL call the Home Assistant service `open_cover`, `close` the service
`close_cover` and `stop` the service `stop_cover`, each in the domain `cover`, for the entity, and
without service data.

#### Scenario: Stop

- **WHEN** a Remote sends the command `stop` for `cover.living_room_blind`
- **THEN** the driver calls the service `stop_cover` of the domain `cover` for `cover.living_room_blind`

### Requirement: The position command sets the position of the cover

The command `position` with the parameter `position`, a whole number from 0 to 100, also when it
is written as `50.0`, SHALL call the Home Assistant service `set_cover_position` of the domain
`cover` for the entity, with the service data `position` and that number. Without such a
position the command SHALL be answered with the result code 400 `BAD_REQUEST`, and no service
SHALL be called.

#### Scenario: Half open

- **WHEN** a Remote sends the command `position` with the parameter `position` 50 for `cover.living_room_blind`
- **THEN** the driver calls the service `set_cover_position` with the service data `position` 50

#### Scenario: No position

- **WHEN** a Remote sends the command `position` without the parameter `position` for `cover.living_room_blind`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Fully closed

- **WHEN** a Remote sends the command `position` with the parameter `position` 0 for `cover.living_room_blind`
- **THEN** the driver calls the service `set_cover_position` with the service data `position` 0

### Requirement: Another command for a cover is rejected

The driver SHALL answer a command for a cover that is not `open`, `close`, `stop` or `position`,
written in lower case, with the result code 400 `BAD_REQUEST`, and SHALL call no service. This
includes the tilt commands of the Integration API.

#### Scenario: Tilt command

- **WHEN** a Remote sends the command `tilt_up` for `cover.living_room_blind`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
