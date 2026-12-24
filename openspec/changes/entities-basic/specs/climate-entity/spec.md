# climate-entity Specification Delta

## ADDED Requirements

### Requirement: A mode without a counterpart gives no state

For a state of Home Assistant that has no counterpart, such as `dry`, a change SHALL have no `state`, and a Remote SHALL keep the last one. After
an interrupted connection to Home Assistant the state SHALL be `UNKNOWN` if there was none before.

#### Scenario: Drying

- **GIVEN** `climate.office` is in the state `cool`
- **WHEN** it changes to `dry` in Home Assistant, with another target temperature
- **THEN** the change has the `target_temperature` and no `state`

### Requirement: A temperature with the command hvac_mode is set as well

When the command `hvac_mode` has the mode `HEAT` or `COOL` and a parameter `temperature` that is a number, the driver SHALL call
`set_hvac_mode` with the mode, and then `set_temperature` with the temperature. With another mode the temperature SHALL be ignored.
A temperature that is no number SHALL be answered with 400 `BAD_REQUEST`, and no service SHALL be called.

#### Scenario: Heating to a temperature

- **WHEN** a Remote sends `hvac_mode` with the parameters `hvac_mode` `HEAT` and `temperature` 21.5 for `climate.office`
- **THEN** the driver calls `climate.set_hvac_mode` with `hvac_mode` `heat`, and then `climate.set_temperature` with `temperature` 21.5

#### Scenario: Switching off with a temperature

- **WHEN** a Remote sends `hvac_mode` with the parameters `hvac_mode` `OFF` and `temperature` 21.5 for `climate.office`
- **THEN** the driver calls `climate.set_hvac_mode` with `hvac_mode` `off`, and no other service

## MODIFIED Requirements

### Requirement: The state is the mode of the Home Assistant entity

The attribute `state` SHALL be `OFF` for the Home Assistant state `off`, `HEAT` for `heat`,
`COOL` for `cool`, `HEAT_COOL` for `heat_cool`, `AUTO` for `auto`, `FAN` for `fan_only`,
`UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`. This SHALL hold for the entity states and every
change.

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

### Requirement: The feature current_temperature follows the reported value

The entity SHALL have the feature `current_temperature` while the attribute `current_temperature`
of the Home Assistant entity is a number. Without the attribute, or with a value that is not a number, the entity SHALL NOT have the
feature. As with every changed definition, a Remote is told at once.

#### Scenario: Thermostat that measures

- **GIVEN** `climate.living_room` has `current_temperature` 22.5
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the feature `current_temperature`

#### Scenario: Value that is not a number

- **GIVEN** `climate.living_room` has a `current_temperature` that is a text
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no feature `current_temperature`

### Requirement: The temperature range and step of Home Assistant are the options

When the attributes `min_temp` and `max_temp` of the Home Assistant entity are both numbers, the entity SHALL have the options `min_temperature`
and `max_temperature` with these values. When `target_temp_step` is a number of at least 0.1, it SHALL have the option
`target_temperature_step` with that value. An entity with none of them SHALL have no options.

#### Scenario: Range and step

- **GIVEN** `climate.living_room` has `min_temp` 10, `max_temp` 30 and `target_temp_step` 0.5
- **WHEN** a Remote asks for the available entities
- **THEN** the options are `min_temperature` 10, `max_temperature` 30 and `target_temperature_step` 0.5

#### Scenario: Range without a step

- **GIVEN** `climate.radiator` has `min_temp` 15 and `max_temp` 25, and no `target_temp_step`
- **WHEN** a Remote asks for the available entities
- **THEN** the options are `min_temperature` 15 and `max_temperature` 25, and no others

### Requirement: Temperatures are reported as Home Assistant gives them

The attribute `current_temperature` SHALL be the value of `current_temperature` of the Home
Assistant entity, and `target_temperature` the value of its attribute `temperature`, when it is a number. The driver
SHALL NOT convert or round a value, also not between temperature units, and SHALL pass on an
empty value (`null`) as such. An attribute Home Assistant does not give SHALL NOT be reported.

#### Scenario: Current and target temperature

- **GIVEN** `climate.bathroom_floor` has `current_temperature` 22.6 and `temperature` 29.5
- **WHEN** its state changes in Home Assistant
- **THEN** a Remote that uses it has `current_temperature` 22.6 and `target_temperature` 29.5

#### Scenario: No target while switched off

- **GIVEN** `climate.bathroom_floor` is `off`, with `current_temperature` 22.6 and an empty `temperature`
- **WHEN** a Remote asks for the entity states
- **THEN** the entity has the `state` `OFF`, `current_temperature` 22.6 and an empty `target_temperature`

#### Scenario: Device without a temperature

- **GIVEN** `climate.fan_coil` has neither `current_temperature` nor `temperature`
- **WHEN** a Remote asks for the entity states
- **THEN** the entity has a `state` and neither `current_temperature` nor `target_temperature`

### Requirement: Each state change of Home Assistant is reported with state and temperatures

For each state change of a climate entity that the driver receives from Home Assistant, it SHALL
report what changed of the state and the temperatures of the two requirements before, taken from
the new state of the entity. To whom it is reported is defined by `entity-catalog`.

#### Scenario: Target temperature changed in Home Assistant

- **GIVEN** `climate.living_room` is in the state `heat`
- **WHEN** its target temperature is set to 21 in Home Assistant
- **THEN** the driver reports a change with the `target_temperature` 21

### Requirement: Any other command is rejected

The driver SHALL accept the commands `on`, `off`, `hvac_mode` and `target_temperature` for a
climate entity. It SHALL answer any other command with the result code 501 `NOT_IMPLEMENTED` and call no service.

#### Scenario: Fan mode

- **WHEN** a Remote sends the command `fan_mode` for `climate.office`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

#### Scenario: Temperature range

- **WHEN** a Remote sends the command `target_temperature_range` for `climate.office`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
