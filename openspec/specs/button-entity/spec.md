# button-entity Specification

## Purpose

A button of the Remote starts something that cannot be controlled further. This capability
defines how a Home Assistant button, input button, script or scene becomes a button entity: what
it carries, the state it has, and the Home Assistant service its one command calls. Which entities
are offered, their identifier and their name are defined by `entity-catalog`, the service call
itself by `home-assistant-connection`.

## Requirements

### Requirement: A button is offered without features, device class and options

An entity of the domains `button`, `input_button`, `script` and `scene` SHALL be offered as a
button that lists no feature, since every button has the feature `press`, and that has no device
class and no options. Its only attribute SHALL be `state`.

#### Scenario: Script

- **GIVEN** Home Assistant has the entity `script.movie_time`
- **WHEN** a Remote asks for the available entities
- **THEN** the button `script.movie_time` lists no feature, has no device class and no options, and has the one attribute `state`

### Requirement: A button is available unless Home Assistant says it is unavailable

The attribute `state` of a button SHALL be `UNAVAILABLE` when the state of the Home Assistant
entity is `unavailable`, and `AVAILABLE` for every other state, also for `unknown`.

#### Scenario: Button that was never pressed

- **GIVEN** `button.doorbell_chime` has the state `unknown` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the attribute `state` of `button.doorbell_chime` is `AVAILABLE`

#### Scenario: Script that is not running

- **GIVEN** `script.movie_time` has the state `off` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `script.movie_time` is `AVAILABLE`

#### Scenario: Unavailable button

- **GIVEN** `button.doorbell_chime` has the state `unavailable` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the attribute `state` of `button.doorbell_chime` is `UNAVAILABLE`

### Requirement: No change is reported for a button

The driver SHALL report no change for an entity of the domains `button`, `input_button`, `script`
and `scene`, whatever changes in Home Assistant. A Remote has the state of its last request for
the available entities or the entity states.

#### Scenario: Button pressed in Home Assistant

- **GIVEN** a Remote that is awake and subscribed to `button.doorbell_chime`
- **WHEN** the button is pressed in Home Assistant
- **THEN** the Remote gets no change for `button.doorbell_chime`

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
the result code 400 `BAD_REQUEST`, and SHALL call no service.

#### Scenario: Command in upper case

- **WHEN** a Remote sends the command `PUSH` for `button.doorbell_chime`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
