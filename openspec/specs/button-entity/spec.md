# button-entity Specification

## Purpose

A button of the Remote starts something that cannot be controlled further. This capability
defines how a Home Assistant button, input button, script or scene becomes a button entity: what
it carries, the state it has, and the Home Assistant service its one command calls. Which entities
are offered, their identifier and their name are defined by `entity-catalog`, the service call
itself by `home-assistant-connection`.

## Requirements

### Requirement: A button is available unless Home Assistant says it is unavailable

The attribute `state` of a button SHALL be `UNAVAILABLE` when the state of the Home Assistant
entity is `unavailable`, and `AVAILABLE` for every other state, also for `unknown`.

#### Scenario: Button that was never pressed

- **GIVEN** `button.doorbell_chime` has the state `unknown` in Home Assistant
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the attribute `state` of `button.doorbell_chime` is `AVAILABLE`

#### Scenario: Script that is not running

- **GIVEN** `script.movie_time` has the state `off` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `script.movie_time` is `AVAILABLE`

#### Scenario: Unavailable button

- **GIVEN** `button.doorbell_chime` has the state `unavailable` in Home Assistant
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the attribute `state` of `button.doorbell_chime` is `UNAVAILABLE`

### Requirement: Push presses a button or an input button

The command `push` for an entity of the domain `button` or `input_button` SHALL call the Home
Assistant service `press` of the domain of the entity, for the entity, and without service data.

#### Scenario: Button

- **WHEN** a Remote sends the command `push` for `button.doorbell_chime`
- **THEN** the driver calls the service `press` of the domain `button` for `button.doorbell_chime`

#### Scenario: Input button

- **WHEN** a Remote sends the command `push` for `input_button.reset_counter`
- **THEN** the driver calls the service `press` of the domain `input_button` for `input_button.reset_counter`

### Requirement: Push activates a scene

The command `push` for an entity of the domain `scene` SHALL call the Home Assistant service
`turn_on` of the domain `scene`, for the entity, and without service data.

#### Scenario: Scene

- **WHEN** a Remote sends the command `push` for `scene.movie_night`
- **THEN** the driver calls the service `turn_on` of the domain `scene` for `scene.movie_night`

### Requirement: Push runs a script by the service of its name

The command `push` for an entity of the domain `script` SHALL call the service of the domain
`script` that has the name of the script, which is the part of the entity identifier after the
dot, for the entity and without service data.

#### Scenario: Script

- **WHEN** a Remote sends the command `push` for `script.movie_time`
- **THEN** the driver calls the service `movie_time` of the domain `script`

### Requirement: Another command for a button is rejected

The driver SHALL answer a command for a button that is not `push`, written in lower case, with
the result code 501 `NOT_IMPLEMENTED`, and SHALL call no service.

#### Scenario: Command in upper case

- **WHEN** a Remote sends the command `PUSH` for `button.doorbell_chime`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

### Requirement: A button reports its availability and no press

When a button becomes unavailable in Home Assistant or available again, the driver SHALL report the change of the attribute `state`. When
it is pressed, or when a script starts or ends, the driver SHALL report nothing.

#### Scenario: Button pressed in Home Assistant

- **GIVEN** a Remote that is awake and subscribed to `button.doorbell_chime`
- **WHEN** the button is pressed in Home Assistant
- **THEN** the Remote gets no change for `button.doorbell_chime`

#### Scenario: Button becomes unavailable

- **GIVEN** a Remote that is awake and subscribed to `button.doorbell_chime`
- **WHEN** the state of the button becomes `unavailable` in Home Assistant
- **THEN** the Remote gets a change with the attribute `state` `UNAVAILABLE`

### Requirement: A button is offered with the feature press only

An entity of the domains `button`, `input_button`, `script` and `scene` SHALL be offered as a
button with the one feature `press`, and without a device class and options. Its only attribute SHALL be `state`.

#### Scenario: Script

- **GIVEN** Home Assistant has the entity `script.movie_time`
- **WHEN** a Remote asks for the available entities
- **THEN** the button `script.movie_time` lists the feature `press` and has no device class and no options
