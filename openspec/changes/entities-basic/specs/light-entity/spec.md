# light-entity Specification Delta

## ADDED Requirements

### Requirement: A parameter out of its range is refused

A command `on` with a `brightness` or a `saturation` that is no whole number from 0 to 255, a `hue` that is none from 0 to 360, or a
`color_temperature` that is none from 0 to 100, SHALL be answered
with the result code 400 `BAD_REQUEST`, and no service SHALL be called. A hue without a saturation, or a saturation without a hue,
SHALL be left out of the service data. A number such as `50.0` is a whole number.

#### Scenario: Brightness out of range

- **WHEN** a Remote sends the command `on` for `light.hallway` with the brightness 256
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

## MODIFIED Requirements

### Requirement: A change of a light is reported with its state and attributes

For a state change that Home Assistant reports for a light, the driver SHALL report what
changed of its state, its brightness, hue, saturation and colour temperature as this
capability defines them. The answer to a request for the entity states SHALL hold these attributes, with the last values as
`entity-catalog` defines.

#### Scenario: Brightness changed in Home Assistant

- **GIVEN** `light.kitchen` is on with the colour mode `hs` and `hs_color` 120.0 and 75.0
- **WHEN** its brightness is set to 200 in Home Assistant
- **THEN** the Remote gets a change of `light.kitchen` with the brightness 200

### Requirement: A light with values that cannot be converted is not offered and not reported

A light SHALL be left out when the driver reads the states from Home Assistant, and its change SHALL
NOT be reported, while a value this capability reads cannot be used: a state other than `on`,
`off`, `unavailable` and `unknown`; an `hs_color` without two values, or above 360 or 100 after
rounding; an `xy_color` without two or an `rgb_color` without three values.

#### Scenario: Colour with one value

- **GIVEN** `light.kitchen` is on with the colour mode `hs` and an `hs_color` with one value when the driver connects
- **WHEN** a Remote asks for the available entities
- **THEN** the answer does not hold `light.kitchen`

### Requirement: Another command is rejected

A command for a light other than `on`, `off` and `toggle` SHALL be answered with the result code
501 `NOT_IMPLEMENTED`, and no service SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `dim_up` for `light.kitchen`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
