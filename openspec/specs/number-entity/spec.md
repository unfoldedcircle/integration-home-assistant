# number-entity Specification

## Purpose

A number, an input number or a counter of Home Assistant is offered to a Remote as an entity of
the type number: one numeric value that can be read and set. This capability defines the options
of the entity (value range, step, decimals, unit, display mode), its device class, how its state
and value are taken from Home Assistant, and which Home Assistant service each command of a
Remote calls, including how the driver calculates a relative change. Which entities are offered,
their identifier and name, and to whom a change is reported are defined by `entity-catalog`; the
service call itself by `home-assistant-connection`.

## Requirements

### Requirement: A number, an input number and a counter are offered as a number with the feature value

An entity of the domain `number`, `input_number` or `counter` SHALL be offered as a number with
the one feature `value`, with the options, the device class and the attributes that the following
requirements define. It SHALL be offered whatever its state in Home Assistant is.

#### Scenario: Number of Home Assistant

- **GIVEN** Home Assistant has the entity `number.amplifier_volume` with the state `65.0`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the number `number.amplifier_volume` with the features `value`

#### Scenario: Counter with a state that is not a number

- **GIVEN** Home Assistant returns `counter.coffee_cups` with the state `foobar`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the number `counter.coffee_cups`

### Requirement: The state of a number is ON, UNAVAILABLE or UNKNOWN

The driver SHALL report the state `UNAVAILABLE` for the Home Assistant state `unavailable`,
`UNKNOWN` for `unknown`, and `ON` for a state that is a finite number. Any other state of Home
Assistant, such as a text or an empty state, SHALL be reported as `UNKNOWN`.

#### Scenario: Numeric state

- **WHEN** `number.amplifier_volume` has the state `65.0` in Home Assistant
- **THEN** the number has the state `ON`

#### Scenario: Unavailable

- **WHEN** `number.amplifier_volume` has the state `unavailable` in Home Assistant
- **THEN** the number has the state `UNAVAILABLE`

#### Scenario: State that is not a number

- **WHEN** `number.amplifier_volume` has the state `foobar` in Home Assistant
- **THEN** the number has the state `UNKNOWN`

### Requirement: The value of a number is the state of Home Assistant

The attribute `value` SHALL be the state of Home Assistant as a number, rounded to 15 significant
digits; a whole number SHALL be given without decimal places. The driver SHALL NOT round the
value to the step or limit it to the range. While the state of the number is `UNAVAILABLE` or
`UNKNOWN`, `value` SHALL be `null`.

#### Scenario: Whole number

- **WHEN** `number.amplifier_volume` has the state `65.0` in Home Assistant
- **THEN** the number has the value 65

#### Scenario: Calculated value of Home Assistant

- **WHEN** `number.amplifier_volume` has the state `0.30000000000000004` in Home Assistant
- **THEN** the number has the value 0.3

#### Scenario: Value finer than the step

- **WHEN** `number.projector_zoom` has the step 0.000001 as option and the state `0.1234567` in Home Assistant
- **THEN** the number has the value 0.1234567

#### Scenario: No value

- **WHEN** `number.amplifier_volume` has the state `unavailable` in Home Assistant
- **THEN** the number has the value `null`

### Requirement: The value range of a number and an input number comes from min, max and step

For the domains `number` and `input_number`, the options `min`, `max` and `step` SHALL be the
attributes `min`, `max` and `step` of the Home Assistant entity. An attribute that is missing or
not a number SHALL be taken as 0 for `min`, 100 for `max` and 1 for `step`; a `step` that is not
above 0 SHALL be taken as 1.

#### Scenario: Input number with half steps

- **WHEN** `input_number.bass` has the attributes `min` -5.0, `max` 5.0 and `step` 0.5
- **THEN** the number has the options `min` -5, `max` 5 and `step` 0.5

#### Scenario: No range attributes

- **WHEN** `number.amplifier_volume` has none of the three attributes
- **THEN** the number has the options `min` 0, `max` 100 and `step` 1

### Requirement: The value range of a counter comes from minimum, maximum and step

For the domain `counter`, the options `min` and `max` SHALL be the attributes `minimum` and
`maximum` of the Home Assistant entity, and `step` its attribute `step`, 1 when it is missing. A
counter without a minimum or a maximum has no limit on that side: the option SHALL be given as
`null`, not left out. Attributes named `min` and `max` SHALL NOT be read for a counter.

#### Scenario: Counter with limits

- **WHEN** `counter.coffee_cups` has the attributes `minimum` 0, `maximum` 10 and `step` 2
- **THEN** the number has the options `min` 0, `max` 10 and `step` 2

#### Scenario: Counter without a maximum

- **WHEN** `counter.coffee_cups` has the attributes `minimum` 0 and `step` 1, and no `maximum`
- **THEN** the number has the options `min` 0 and `max` `null`

### Requirement: A step below 0.000001 is offered as 0.000001

When the step of the Home Assistant entity is smaller than 0.000001, the option `step` SHALL be
0.000001, the smallest step of a number of the Remote.

#### Scenario: Very fine step

- **WHEN** `number.projector_zoom` has the attribute `step` 0.0000001
- **THEN** the number has the option `step` 0.000001

### Requirement: The option decimals follows the step and the limits

The option `decimals` SHALL be the largest number of decimal places among the option `step`, the
minimum and the maximum, at most 6. A limit that a counter does not have SHALL count as 0.

#### Scenario: Half steps

- **WHEN** `input_number.bass` has `min` -5.0, `max` 5.0 and `step` 0.5
- **THEN** the number has the option `decimals` 1

#### Scenario: Whole steps

- **WHEN** `number.amplifier_volume` has `min` 0, `max` 100 and `step` 1.0
- **THEN** the number has the option `decimals` 0

#### Scenario: Fine step

- **WHEN** `number.projector_zoom` has `min` 0, `max` 1 and `step` 0.001
- **THEN** the number has the option `decimals` 3

### Requirement: Unit and display mode are taken from Home Assistant

The option `unit` SHALL be the attribute `unit_of_measurement` of the Home Assistant entity when
it is a text that is not empty; otherwise the number SHALL have no option `unit`. The option
`display_mode` SHALL be `auto` for the attribute `mode` `auto`, `slider` for `slider` and
`stepper` for `box`; with another value or without the attribute the number SHALL have no option
`display_mode`.

#### Scenario: Slider in decibel

- **WHEN** `input_number.bass` has the attributes `unit_of_measurement` `dB` and `mode` `slider`
- **THEN** the number has the options `unit` `dB` and `display_mode` `slider`

#### Scenario: Input box

- **WHEN** `number.amplifier_volume` has the attribute `mode` `box`
- **THEN** the number has the option `display_mode` `stepper`

#### Scenario: Neither attribute

- **WHEN** `counter.coffee_cups` has no `unit_of_measurement` and no `mode`
- **THEN** the number has neither the option `unit` nor the option `display_mode`

### Requirement: The device class is taken over where the Remote has the same one

The number SHALL have the device class of the Home Assistant entity when that is `battery`,
`current`, `energy`, `humidity`, `illuminance`, `power`, `temperature` or `voltage`, and for
`duration` when the unit is `ms`, `s`, `min`, `h` or `d` or there is no unit. With any other
device class, or without one, the number SHALL have no device class. The unit of Home Assistant
SHALL be given in every case, and no value SHALL be converted.

#### Scenario: Temperature in Fahrenheit

- **WHEN** `number.sauna_target` has the device class `temperature` and the unit `°F`
- **THEN** the number has the device class `temperature` and the option `unit` `°F`

#### Scenario: Measured sound level

- **WHEN** `number.noise_threshold` has the device class `sound_pressure` and the unit `dB`
- **THEN** the number has no device class, and the option `unit` `dB`

#### Scenario: Duration in a unit the Remote does not have

- **WHEN** `number.pulse_length` has the device class `duration` and the unit `μs`
- **THEN** the number has no device class

### Requirement: A change of a number is reported with its state and value

When Home Assistant reports a state change of a number, the driver SHALL report the change with
the attributes `state` and `value`, as the requirements above define them. A number that becomes
unavailable or unknown SHALL be reported with the value `null`.

#### Scenario: Value changed in Home Assistant

- **GIVEN** a Remote that is awake and subscribed to `input_number.scene_intensity`
- **WHEN** its state changes from `40.0` to `45.0` in Home Assistant
- **THEN** the Remote gets a change of `input_number.scene_intensity` with the value 45

#### Scenario: Number becomes unavailable

- **GIVEN** a Remote that is awake and subscribed to `number.amplifier_volume`
- **WHEN** the number becomes `unavailable` in Home Assistant
- **THEN** the Remote gets a change with the state `UNAVAILABLE` and the value `null`

### Requirement: A changed value range reaches a Remote with the next reading of the entities

When the range or the step of a number changes in Home Assistant, the driver SHALL send a Remote
nothing about the options. The options SHALL have the new values in the next answer to a request
for the available entities. Commands SHALL be processed with the new range from the state change
on.

#### Scenario: Maximum raised in Home Assistant

- **GIVEN** `input_number.scene_intensity` was offered with `max` 100
- **WHEN** its maximum is set to 200 in Home Assistant, and a Remote then sends `set_value` with the value 150
- **THEN** the Remote gets no message about the options, and the driver calls `set_value` with the value 150

### Requirement: The commands use the range and the value Home Assistant last gave

For the commands of a number the driver SHALL use the value range, the step and the value that
Home Assistant last gave for it, with the entity states or with a state change, since the
connection to Home Assistant was started, as `connection-lifecycle` defines it. Until Home
Assistant has given them, the range and the value of the number SHALL count as not known.

#### Scenario: Value read with the entity states

- **GIVEN** a Remote asked for the entity states, and Home Assistant returned `number.amplifier_volume` with the state `50` and the range 0 to 100
- **WHEN** the Remote sends the command `increment` for it
- **THEN** the driver calls `set_value` with the value 51

### Requirement: The command set_value sends the value rounded to the step and within the range

For `set_value` with a numeric parameter `value`, the driver SHALL call the service `set_value` of
the domain of the entity with the service data `value`. For a number and an input number the
value SHALL be rounded to the nearest step, counted from the minimum, and then limited to the
range of the entity; a whole number SHALL be sent without decimal places.

#### Scenario: Value between two steps

- **GIVEN** `number.amplifier_volume` has the range 0 to 100 and the step 1
- **WHEN** a Remote sends `set_value` with the value 42.4
- **THEN** the driver calls `number.set_value` with the service data `value` 42

#### Scenario: Value above the maximum

- **GIVEN** `number.amplifier_volume` has the range 0 to 100 and the step 1
- **WHEN** a Remote sends `set_value` with the value 101
- **THEN** the driver calls `number.set_value` with the service data `value` 100

#### Scenario: Half steps

- **GIVEN** `input_number.bass` has the range -5 to 5 and the step 0.5
- **WHEN** a Remote sends `set_value` with the value 1.3
- **THEN** the driver calls `input_number.set_value` with the service data `value` 1.5

#### Scenario: Maximum between two steps

- **GIVEN** `number.lens_shift` has the range 0 to 2.5 and the step 1
- **WHEN** a Remote sends `set_value` with the value 3
- **THEN** the driver calls `number.set_value` with the service data `value` 2.5

### Requirement: The command set_value of a counter sends a whole multiple of the step

For a counter the value of `set_value` SHALL be rounded to the nearest multiple of the step of
the counter, the step taken as a whole number of at least 1, and limited to the multiples of the
step within its minimum and maximum. It SHALL be sent as a whole number.

#### Scenario: Value between two multiples

- **GIVEN** `counter.coffee_cups` has the range 1 to 9 and the step 2
- **WHEN** a Remote sends `set_value` with the value 5
- **THEN** the driver calls `counter.set_value` with the service data `value` 6

#### Scenario: Value below the minimum

- **GIVEN** `counter.coffee_cups` has the range 1 to 9 and the step 2
- **WHEN** a Remote sends `set_value` with the value 0
- **THEN** the driver calls `counter.set_value` with the service data `value` 2

#### Scenario: Counter without limits

- **GIVEN** `counter.visitors` has the step 1 and no limits
- **WHEN** a Remote sends `set_value` with the value 1000001.4
- **THEN** the driver calls `counter.set_value` with the service data `value` 1000001

### Requirement: The command set_value passes the value on while the range is not known

While the range of the entity is not known, the driver SHALL send the value of `set_value` as it
was given for a number and an input number, and rounded to a whole number for a counter.

#### Scenario: Number whose range is not known

- **GIVEN** Home Assistant has not given the range of `number.amplifier_volume` since the connection was started
- **WHEN** a Remote sends `set_value` with the value 42.25
- **THEN** the driver calls `number.set_value` with the service data `value` 42.25

#### Scenario: Counter whose range is not known

- **GIVEN** Home Assistant has not given the range of `counter.coffee_cups` since the connection was started
- **WHEN** a Remote sends `set_value` with the value 4.6
- **THEN** the driver calls `counter.set_value` with the service data `value` 5

### Requirement: The command set_value needs a numeric value

A `set_value` command without parameters, without the parameter `value`, or with a `value` that
is not a number SHALL be answered with the result code 400 `BAD_REQUEST`, and no service SHALL be
called. A parameter `duration` SHALL be ignored: the number has no feature `transition`.

#### Scenario: Value as text

- **WHEN** a Remote sends `set_value` for `number.amplifier_volume` with the value `"42"`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Value with a duration

- **GIVEN** `number.amplifier_volume` has the range 0 to 100 and the step 1
- **WHEN** a Remote sends `set_value` with the value 80 and the duration 2000
- **THEN** the driver calls `number.set_value` with the service data `value` 80 and nothing else

### Requirement: Increment and decrement of an input number and a counter use their own services

For `increment` and `decrement` of an input number or a counter, the driver SHALL call the
service `increment` or `decrement` of the domain of the entity, without service data, when the
command has no parameter `step` or one that equals the step of the entity, unless that step is
below 0.000001 in Home Assistant. It SHALL do so also when the command has no `step` and the
range of the entity is not known.

#### Scenario: Input number without a step

- **GIVEN** `input_number.scene_intensity` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `increment` without parameters
- **THEN** the driver calls `input_number.increment` without service data

#### Scenario: Step of the entity

- **GIVEN** `input_number.bass` has the range 0 to 10 and the step 0.5
- **WHEN** a Remote sends the command `increment` with the step 0.5
- **THEN** the driver calls `input_number.increment` without service data

#### Scenario: Counter whose range is not known

- **GIVEN** Home Assistant has not given the range of `counter.coffee_cups` since the connection was started
- **WHEN** a Remote sends the command `decrement` without parameters
- **THEN** the driver calls `counter.decrement` without service data

### Requirement: Increment and decrement with another step, and of a number, set a calculated value

For `increment` and `decrement` of a `number`, of an input number or a counter with a parameter
`step` that differs from the step of the entity, and of an entity whose step in Home Assistant is
below 0.000001, the driver SHALL call `set_value` with the current value plus or minus the step:
the parameter `step`, or the option `step` without it. The result SHALL be rounded and limited as
for the command `set_value`.

#### Scenario: Number without a step parameter

- **GIVEN** `number.amplifier_volume` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `increment` without parameters
- **THEN** the driver calls `number.set_value` with the service data `value` 51

#### Scenario: Larger step

- **GIVEN** `number.amplifier_volume` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `decrement` with the step 10
- **THEN** the driver calls `number.set_value` with the service data `value` 40

#### Scenario: Step beyond the maximum

- **GIVEN** `number.amplifier_volume` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `increment` with the step 100
- **THEN** the driver calls `number.set_value` with the service data `value` 100

#### Scenario: Input number with another step

- **GIVEN** `input_number.scene_intensity` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `increment` with the step 5
- **THEN** the driver calls `input_number.set_value` with the service data `value` 55

#### Scenario: Counter with another step

- **GIVEN** `counter.visitors` has the step 1, no limits and the value -3
- **WHEN** a Remote sends the command `increment` with the step 5
- **THEN** the driver calls `counter.set_value` with the service data `value` 2

### Requirement: A calculated increment or decrement needs a known value

When the driver has to calculate the new value and the range of the entity is not known, or its
value is not known because the entity is unavailable or unknown, the command SHALL be answered
with the result code 503 `SERVICE_UNAVAILABLE` and a text that says that the current value is
not known. No service SHALL be called.

#### Scenario: Number that is unavailable

- **GIVEN** `number.amplifier_volume` has the state `unavailable` in Home Assistant
- **WHEN** a Remote sends the command `increment`
- **THEN** the command is answered with 503 `SERVICE_UNAVAILABLE`, and nothing is sent to Home Assistant

#### Scenario: Other step while the range is not known

- **GIVEN** Home Assistant has not given the range of `input_number.scene_intensity` since the connection was started
- **WHEN** a Remote sends the command `increment` with the step 5
- **THEN** the command is answered with 503 `SERVICE_UNAVAILABLE`

### Requirement: A step that is not a positive number is rejected

An `increment` or `decrement` command with a parameter `step` that is not a number above 0 SHALL
be answered with the result code 400 `BAD_REQUEST`, for every domain, and no service SHALL be
called.

#### Scenario: Step of zero

- **WHEN** a Remote sends the command `increment` for `counter.coffee_cups` with the step 0
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: Commands in quick succession build on the value the driver expects

After a command the driver SHALL take the value it expects as the current value of the entity for
the next `increment` or `decrement`: the value it sent with `set_value`, or the current value
plus or minus the step of the entity, limited to the range, after the service `increment` or
`decrement`. It SHALL do so for 2 seconds, until Home Assistant reports that value. A state
change with another value within that time SHALL NOT replace the expected value.

#### Scenario: Three increments before Home Assistant reports

- **GIVEN** `number.amplifier_volume` has the range 0 to 100, the step 1 and the value 50
- **WHEN** a Remote sends the command `increment` three times before Home Assistant reports a change
- **THEN** the driver calls `number.set_value` with the values 51, 52 and 53

#### Scenario: Report of an earlier command

- **GIVEN** the driver has sent the values 51 and 52 for `number.amplifier_volume` within a second
- **WHEN** Home Assistant reports the value 51, and the Remote sends `increment` again right away
- **THEN** the driver calls `number.set_value` with the value 53

#### Scenario: No report within 2 seconds

- **GIVEN** the driver expects the value 60 for `number.amplifier_volume`, and Home Assistant last reported 50
- **WHEN** a Remote sends the command `increment` more than 2 seconds after the command before
- **THEN** the driver calls `number.set_value` with the value 51

### Requirement: Other commands of a number are rejected

A command for a number other than `set_value`, `increment` and `decrement` SHALL be answered with
the result code 400 `BAD_REQUEST` and a text that lists these three commands, and no service
SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `reset` for `counter.coffee_cups`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
