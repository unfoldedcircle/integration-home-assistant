# switch-entity Specification

## Purpose

A switch of the Remote is something that is on or off. This capability defines how a Home
Assistant switch or input boolean becomes a switch entity: its features and device class, the
state it reports, and the Home Assistant service each command calls. Which entities are offered,
their identifier and their name are defined by `entity-catalog`, the service call itself by
`home-assistant-connection`.

## Requirements

### Requirement: A switch is offered with the feature toggle

An entity of the domains `switch` and `input_boolean` SHALL be offered as a switch with the one
listed feature `toggle`, next to the feature `on_off` that every switch has. It SHALL have no
options, and the attribute `state` as its only attribute.

#### Scenario: Switch of Home Assistant

- **GIVEN** Home Assistant has the entity `switch.desk_lamp` with the state `on`
- **WHEN** a Remote asks for the available entities, and for the entity states after it subscribed
- **THEN** the switch `switch.desk_lamp` lists the feature `toggle`, has no options, and has the one attribute `state`

### Requirement: The device class of a switch is outlet or switch

The driver SHALL give the switch the device class `outlet` or `switch` when the attribute
`device_class` of the Home Assistant entity has that value. With another value or without the
attribute, the switch SHALL have no device class.

#### Scenario: Outlet

- **GIVEN** `switch.coffee_machine` has the device class `outlet` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the switch has the device class `outlet`

#### Scenario: Input boolean

- **GIVEN** `input_boolean.guest_mode`, which has no device class in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the switch has no device class

### Requirement: The state of a switch is the Home Assistant state in upper case

The attribute `state` SHALL be `ON` for the Home Assistant state `on`, `OFF` for `off`,
`UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`. An entity with another state cannot
be converted, as `entity-catalog` defines.

#### Scenario: Switched on

- **GIVEN** `switch.desk_lamp` has the state `on` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `switch.desk_lamp` is `ON`

#### Scenario: Unavailable

- **GIVEN** `switch.desk_lamp` has the state `unavailable` in Home Assistant
- **WHEN** a Remote asks for the entity states
- **THEN** the attribute `state` of `switch.desk_lamp` is `UNAVAILABLE`

### Requirement: A changed state of a switch is reported

When the state of the entity changes in Home Assistant, the driver SHALL report a change with the
attribute `state`, by the same mapping. A change to a state that cannot be converted SHALL NOT be
reported.

#### Scenario: Switched off in Home Assistant

- **GIVEN** a Remote that is awake and subscribed to `switch.desk_lamp`
- **WHEN** `switch.desk_lamp` is switched off in Home Assistant
- **THEN** the Remote gets a change of `switch.desk_lamp` with the attribute `state` `OFF`

### Requirement: The commands of a switch call the on, off and toggle services

The command `on` SHALL call the Home Assistant service `turn_on`, `off` the service `turn_off`
and `toggle` the service `toggle`, each in the domain of the entity, for the entity, and without
service data.

#### Scenario: On

- **WHEN** a Remote sends the command `on` for `switch.desk_lamp`
- **THEN** the driver calls the service `turn_on` of the domain `switch` for `switch.desk_lamp`

#### Scenario: Toggle of an input boolean

- **WHEN** a Remote sends the command `toggle` for `input_boolean.guest_mode`
- **THEN** Home Assistant toggles `input_boolean.guest_mode` with the service `toggle` of the domain `input_boolean`

### Requirement: Another command for a switch is rejected

The driver SHALL answer a command for a switch that is not `on`, `off` or `toggle`, written in
lower case, with the result code 501 `NOT_IMPLEMENTED`, and SHALL call no service.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `dim` for `switch.desk_lamp`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
