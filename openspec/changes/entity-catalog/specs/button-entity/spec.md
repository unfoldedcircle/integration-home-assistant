# button-entity Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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

### Requirement: Another command for a button is rejected

The driver SHALL answer a command for a button that is not `push`, written in lower case, with
the result code 501 `NOT_IMPLEMENTED`, and SHALL call no service.

#### Scenario: Command in upper case

- **WHEN** a Remote sends the command `PUSH` for `button.doorbell_chime`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

## REMOVED Requirements

### Requirement: No change is reported for a button

**Reason**: Every change of an entity is given to the SDK, which reports what differs (ADR 0003 item 7).
**Migration**: "A button reports its availability and no press".

### Requirement: A button is offered without features, device class and options

**Reason**: The SDK lists the feature `press`, which every button has by the Integration API (section 5.1 of the migration plan).
**Migration**: "A button is offered with the feature press only".
