# number-entity Specification Delta

## ADDED Requirements

### Requirement: A changed value range is told at once

When the range or the step of a number changes in Home Assistant, the driver SHALL send the new definition as `entity-catalog` defines, and SHALL process
commands with the new range from the state change on.

#### Scenario: Maximum raised in Home Assistant

- **GIVEN** `input_number.scene_intensity` was offered with `max` 100
- **WHEN** its maximum is set to 200 in Home Assistant, and a Remote then sends `set_value` with the value 150
- **THEN** the Remote gets the definition with `max` 200, and the driver calls `set_value` with the value 150

## MODIFIED Requirements

### Requirement: The value of a number is the state of Home Assistant

The attribute `value` SHALL be the state of Home Assistant as a number, rounded to 15 significant
digits. The driver SHALL NOT round the
value to the step or limit it to the range. While the state of the number is `UNAVAILABLE` or
`UNKNOWN`, `value` SHALL be `null`.

#### Scenario: Whole number

- **WHEN** `number.amplifier_volume` has the state `65.0` in Home Assistant
- **THEN** the number has the value 65, which may be written `65.0`

#### Scenario: Calculated value of Home Assistant

- **WHEN** `number.amplifier_volume` has the state `0.30000000000000004` in Home Assistant
- **THEN** the number has the value 0.3

#### Scenario: Value finer than the step

- **WHEN** `number.projector_zoom` has the step 0.000001 as option and the state `0.1234567` in Home Assistant
- **THEN** the number has the value 0.1234567

#### Scenario: No value

- **WHEN** `number.amplifier_volume` has the state `unavailable` in Home Assistant
- **THEN** the number has the value `null`

### Requirement: The commands use the range and the value Home Assistant last gave

For the commands of a number the driver SHALL use the value range, the step and the value that
Home Assistant last gave for it, with the entity states or with a state change.

#### Scenario: Value read with the entity states

- **GIVEN** the driver has read the states, and Home Assistant returned `number.amplifier_volume` with the state `50` and the range 0 to 100
- **WHEN** the Remote sends the command `increment` for it
- **THEN** the driver calls `set_value` with the value 51

### Requirement: Other commands of a number are rejected

A command for a number other than `set_value`, `increment` and `decrement` SHALL be answered with
the result code 501 `NOT_IMPLEMENTED`, and no service SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `reset` for `counter.coffee_cups`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

## REMOVED Requirements

### Requirement: A changed value range reaches a Remote with the next reading of the entities

**Reason**: A changed definition is told at once (ADR 0003 item 7).
**Migration**: "A changed value range is told at once".

### Requirement: The command set_value passes the value on while the range is not known

**Reason**: The driver offers a number only after Home Assistant gave its range, and keeps it as long as the number is offered.
**Migration**: None. A command for a number that is not offered is answered with 404 `NOT_FOUND`.
