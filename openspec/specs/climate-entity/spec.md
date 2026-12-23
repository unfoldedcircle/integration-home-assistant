# climate-entity Specification

## Purpose

A climate entity of Home Assistant, such as a thermostat or an air conditioner, is offered to a
Remote as a climate entity. This capability defines how its features and options are derived from
the Home Assistant entity, which state and temperatures are reported, and which Home Assistant
service each command calls. Which entities are offered, their identifier and name, and to whom a
change is reported are defined by `entity-catalog`; the service call itself by
`home-assistant-connection`.

## Requirements

### Requirement: A climate entity is offered whatever its state is

An entity of the Home Assistant domain `climate` SHALL be offered as a climate entity whatever
its state in Home Assistant is, with a list of features, which may be empty, and without a device
class. The features and options SHALL be those of the following requirements and no others.

#### Scenario: Thermostat with no known capability

- **GIVEN** Home Assistant has `climate.living_room` with the state `heat` and only a friendly name
- **WHEN** a Remote asks for the available entities
- **THEN** the entity is offered as a climate entity with an empty list of features, no options and no device class

### Requirement: The modes of the Home Assistant entity give the features on_off, heat and cool

The entity SHALL have the feature `on_off` when the attribute `hvac_modes` of the Home Assistant
entity holds `off`, the feature `heat` when it holds `heat`, and the feature `cool` when it holds
`cool`. Any other mode in `hvac_modes` SHALL add no feature. Without `hvac_modes` the entity SHALL
have none of the three.

#### Scenario: Heating and cooling device

- **GIVEN** `climate.bathroom_floor` has the `hvac_modes` `off`, `heat` and `cool`
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the features `on_off`, `heat` and `cool`

#### Scenario: Modes without a feature

- **GIVEN** `climate.office` has the `hvac_modes` `off`, `heat`, `cool`, `auto` and `fan_only`
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has `on_off`, `heat` and `cool`, and no feature for `auto` or `fan_only`

#### Scenario: Heating only

- **GIVEN** `climate.radiator` has the one `hvac_modes` entry `heat`
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the feature `heat`, and neither `on_off` nor `cool`

### Requirement: The feature target_temperature follows the supported features

The entity SHALL have the feature `target_temperature` when the attribute `supported_features`
of the Home Assistant entity is a number with the bit of the value 1 set, the target temperature
of Home Assistant. Without the attribute, or when it is not a number, the entity SHALL NOT have
the feature.

#### Scenario: Target temperature supported

- **GIVEN** `climate.bathroom_floor` has `supported_features` 17
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the feature `target_temperature`

#### Scenario: Only a temperature range supported

- **GIVEN** `climate.office` has `supported_features` 2
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no feature `target_temperature`

#### Scenario: No supported features

- **GIVEN** `climate.radiator` has no attribute `supported_features`
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no feature `target_temperature`

### Requirement: The feature current_temperature follows the reported value

The entity SHALL have the feature `current_temperature` when the attribute `current_temperature`
of the Home Assistant entity is a number at the moment the available entities are read. Without
the attribute, or with a value that is not a number, the entity SHALL NOT have the feature.

#### Scenario: Thermostat that measures

- **GIVEN** `climate.living_room` has `current_temperature` 22.5
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the feature `current_temperature`

#### Scenario: Value that is not a number

- **GIVEN** `climate.living_room` has a `current_temperature` that is a text
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no feature `current_temperature`

### Requirement: The temperature range and step of Home Assistant are the options

The entity SHALL have the option `min_temperature` with the value of the attribute `min_temp` of
the Home Assistant entity, `max_temperature` with the value of `max_temp`, and
`target_temperature_step` with the value of `target_temp_step`, each unchanged and only when the
attribute is a number. An entity with none of them SHALL have no options.

#### Scenario: Range and step

- **GIVEN** `climate.living_room` has `min_temp` 10, `max_temp` 30 and `target_temp_step` 0.5
- **WHEN** a Remote asks for the available entities
- **THEN** the options are `min_temperature` 10, `max_temperature` 30 and `target_temperature_step` 0.5

#### Scenario: Range without a step

- **GIVEN** `climate.radiator` has `min_temp` 15 and `max_temp` 25, and no `target_temp_step`
- **WHEN** a Remote asks for the available entities
- **THEN** the options are `min_temperature` 15 and `max_temperature` 25, and no others

### Requirement: The state is the mode of the Home Assistant entity

The attribute `state` SHALL be `OFF` for the Home Assistant state `off`, `HEAT` for `heat`,
`COOL` for `cool`, `HEAT_COOL` for `heat_cool`, `AUTO` for `auto`, `FAN` for `fan_only`,
`UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`. This SHALL hold for the available
entities, the entity states and every change.

#### Scenario: Heating

- **WHEN** `climate.bathroom_floor` changes to the state `heat` in Home Assistant
- **THEN** the change has the `state` `HEAT`

#### Scenario: Fan only

- **GIVEN** `climate.office` has the state `fan_only`
- **WHEN** a Remote asks for the entity states
- **THEN** the entity has the `state` `FAN`

#### Scenario: Unavailable

- **WHEN** `climate.office` changes to the state `unavailable` in Home Assistant
- **THEN** the change has the `state` `UNAVAILABLE`

### Requirement: Temperatures are reported as Home Assistant gives them

The attribute `current_temperature` SHALL be the value of `current_temperature` of the Home
Assistant entity, and `target_temperature` the value of its attribute `temperature`. The driver
SHALL NOT convert or round a value, also not between temperature units, and SHALL pass on an
empty value (`null`) as such. An attribute Home Assistant does not give SHALL NOT be reported.

#### Scenario: Current and target temperature

- **GIVEN** `climate.bathroom_floor` has `current_temperature` 22.6 and `temperature` 29.5
- **WHEN** its state changes in Home Assistant
- **THEN** the change has `current_temperature` 22.6 and `target_temperature` 29.5

#### Scenario: No target while switched off

- **GIVEN** `climate.bathroom_floor` is `off`, with `current_temperature` 22.6 and an empty `temperature`
- **WHEN** its state changes in Home Assistant
- **THEN** the change has the `state` `OFF`, `current_temperature` 22.6 and an empty `target_temperature`

#### Scenario: Device without a temperature

- **GIVEN** `climate.fan_coil` has neither `current_temperature` nor `temperature`
- **WHEN** a Remote asks for the entity states
- **THEN** the entity has a `state` and neither `current_temperature` nor `target_temperature`

### Requirement: Each state change of Home Assistant is reported with state and temperatures

For each state change of a climate entity that the driver receives from Home Assistant, it SHALL
report one change with the state and the temperatures of the two requirements before, taken from
the new state of the entity. To whom it is reported is defined by `entity-catalog`.

#### Scenario: Target temperature changed in Home Assistant

- **GIVEN** `climate.living_room` is in the state `heat`
- **WHEN** its target temperature is set to 21 in Home Assistant
- **THEN** the driver reports a change with the `state` `HEAT` and `target_temperature` 21

### Requirement: The commands on and off call the services of the same meaning

The command `on` SHALL call the Home Assistant service `turn_on` of the domain `climate` for the
entity, and the command `off` the service `turn_off`, both without service data.

#### Scenario: Switch on

- **WHEN** a Remote sends the command `on` for `climate.bathroom_floor`
- **THEN** the driver calls `climate.turn_on` for `climate.bathroom_floor` without service data

#### Scenario: Switch off

- **WHEN** a Remote sends the command `off` for `climate.bathroom_floor`
- **THEN** the driver calls `climate.turn_off` for `climate.bathroom_floor` without service data

### Requirement: The command hvac_mode sets the mode of the Home Assistant entity

The command `hvac_mode` SHALL call the service `set_hvac_mode` with the service data `hvac_mode`
taken from the parameter `hvac_mode` of the command: `off` for `OFF`, `heat` for `HEAT`, `cool`
for `COOL`, `heat_cool` for `HEAT_COOL`, `auto` for `AUTO` and `fan_only` for `FAN`. The driver
SHALL NOT check the mode against the features or the `hvac_modes` of the entity.

#### Scenario: Cooling

- **WHEN** a Remote sends `hvac_mode` with the parameter `hvac_mode` `COOL` for `climate.office`
- **THEN** the driver calls `climate.set_hvac_mode` with `hvac_mode` `cool`

#### Scenario: Fan only

- **WHEN** a Remote sends `hvac_mode` with the parameter `hvac_mode` `FAN` for `climate.office`
- **THEN** the driver calls `climate.set_hvac_mode` with `hvac_mode` `fan_only`

#### Scenario: Mode without a feature

- **GIVEN** `climate.office` is offered without a feature for the automatic mode
- **WHEN** a Remote sends `hvac_mode` with the parameter `hvac_mode` `AUTO`
- **THEN** the driver calls `climate.set_hvac_mode` with `hvac_mode` `auto`

### Requirement: A hvac_mode command without a valid mode is rejected

The driver SHALL answer the command `hvac_mode` with the result code 400 `BAD_REQUEST`, and call
no service, when the command has no parameters, or when its parameter `hvac_mode` is missing, is
not a text or is another value than the six of the requirement before, which are matched in
upper case only.

#### Scenario: Unknown mode

- **WHEN** a Remote sends `hvac_mode` with the parameter `hvac_mode` `DRY`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: No parameters

- **WHEN** a Remote sends `hvac_mode` without parameters
- **THEN** the command is answered with 400 `BAD_REQUEST`

### Requirement: The command target_temperature sets the target temperature

The command `target_temperature` SHALL call the service `set_temperature` with the service data
`temperature`, the number of the parameter `temperature` of the command. The driver SHALL NOT
convert the value between temperature units and SHALL NOT check it against the range or the step
of the entity.

#### Scenario: New target temperature

- **WHEN** a Remote sends `target_temperature` with the parameter `temperature` 22.5 for `climate.bathroom_floor`
- **THEN** the driver calls `climate.set_temperature` for `climate.bathroom_floor` with `temperature` 22.5

#### Scenario: Value outside the range of the entity

- **GIVEN** `climate.radiator` is offered with `max_temperature` 25
- **WHEN** a Remote sends `target_temperature` with the parameter `temperature` 40
- **THEN** the driver calls `climate.set_temperature` with `temperature` 40

### Requirement: A target_temperature command without a number is rejected

The driver SHALL answer the command `target_temperature` with the result code 400 `BAD_REQUEST`,
and call no service, when the command has no parameters, or when its parameter `temperature` is
missing or is not a number.

#### Scenario: Temperature as a text

- **WHEN** a Remote sends `target_temperature` with the parameter `temperature` `"22.5"`, a text
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: No temperature

- **WHEN** a Remote sends `target_temperature` with parameters that hold no `temperature`
- **THEN** the command is answered with 400 `BAD_REQUEST`

### Requirement: Any other command is rejected

The driver SHALL accept the commands `on`, `off`, `hvac_mode` and `target_temperature` for a
climate entity. It SHALL answer any other command with the result code 400 `BAD_REQUEST` and a
message that names the command and lists these four, and call no service.

#### Scenario: Fan mode

- **WHEN** a Remote sends the command `fan_mode` for `climate.office`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and the message lists `on`, `off`, `hvac_mode` and `target_temperature`

#### Scenario: Temperature range

- **WHEN** a Remote sends the command `target_temperature_range` for `climate.office`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
