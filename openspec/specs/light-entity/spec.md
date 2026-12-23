# light-entity Specification

## Purpose

A light of Home Assistant is offered to a Remote as an entity of the type light. This capability
defines which features the entity has, how its state, brightness, colour and colour temperature
are taken from Home Assistant, and which Home Assistant service each command of a Remote calls.
Which entities are offered, their identifier and name, and to whom a change is reported are
defined by `entity-catalog`; the service call itself by `home-assistant-connection`.

## Requirements

### Requirement: The features of a light follow its supported colour modes

A light SHALL always have the feature `toggle`. From the attribute `supported_color_modes` of
Home Assistant it SHALL get `dim` when a mode is `brightness`, `color_temp`, `hs`, `rgb`, `rgbw`,
`rgbww` or `xy`, `color` when a mode is `hs`, `rgb`, `rgbw`, `rgbww` or `xy`, and
`color_temperature` when a mode is `color_temp`. Any other mode, and a light without the
attribute, SHALL add no feature.

#### Scenario: Dimmable light

- **GIVEN** `light.hallway` with the supported colour modes `brightness`
- **WHEN** a Remote asks for the available entities
- **THEN** the light has exactly the features `toggle` and `dim`

#### Scenario: Colour light with colour temperature

- **GIVEN** `light.kitchen` with the supported colour modes `color_temp` and `xy`
- **WHEN** a Remote asks for the available entities
- **THEN** the light has the features `toggle`, `dim`, `color` and `color_temperature`

#### Scenario: Light that can only be switched

- **GIVEN** `light.garage` with the supported colour mode `onoff`
- **WHEN** a Remote asks for the available entities
- **THEN** the light has the feature `toggle` only

### Requirement: A light has no device class and no options

A light SHALL be offered without a device class and without options. It SHALL NOT name a number
of colour temperature steps.

#### Scenario: Options of a light

- **GIVEN** `light.kitchen` with the supported colour mode `color_temp`
- **WHEN** a Remote asks for the available entities
- **THEN** the light has no device class and no options

### Requirement: The state of a light is its state in Home Assistant

The attribute `state` of a light SHALL be `ON`, `OFF`, `UNAVAILABLE` or `UNKNOWN` for the Home
Assistant states `on`, `off`, `unavailable` and `unknown`.

#### Scenario: Light switched off

- **WHEN** `light.kitchen` gets the state `off` in Home Assistant
- **THEN** the change reported for it has the state `OFF`

#### Scenario: Light that cannot be reached

- **WHEN** `light.kitchen` gets the state `unavailable` in Home Assistant
- **THEN** the change reported for it has the state `UNAVAILABLE`

### Requirement: The brightness is the brightness of Home Assistant

When the attribute `brightness` of Home Assistant is a whole number, the light SHALL have the
attribute `brightness` with that number, 0 to 255, whatever its colour mode. Otherwise, as while
the light is off, the light SHALL have no attribute `brightness`.

#### Scenario: Dimmed light

- **WHEN** `light.hallway` is on with the brightness 128 in Home Assistant
- **THEN** the light has the state `ON` and the brightness 128

#### Scenario: Light that is off

- **WHEN** `light.hallway` is off and Home Assistant gives no brightness
- **THEN** the light has the state `OFF` and no attribute `brightness`

### Requirement: Hue and saturation are taken from the colour of Home Assistant

While the attribute `color_mode` of Home Assistant is `hs`, `xy`, `rgb`, `rgbw` or `rgbww` and
the attribute `hs_color` is given, the light SHALL have `hue`, the first value of `hs_color`
rounded to a whole number of degrees, 0 to 360, and `saturation`, the second value rounded to a
whole percent and then scaled from 0 to 100 to 0 to 255, rounded to a whole number.

#### Scenario: Colour in hue and saturation

- **WHEN** `light.kitchen` is on with the colour mode `hs` and `hs_color` 120.0 and 75.0
- **THEN** the light has the hue 120 and the saturation 191

### Requirement: Without hs_color the colour is converted from xy or rgb

When `hs_color` is not given, the driver SHALL convert the colour itself: for the colour mode `xy`
from `xy_color`, as the colour at full brightness, and for the colour modes `rgb`, `rgbw` and
`rgbww` from `rgb_color`. Hue and saturation SHALL be scaled and rounded as with `hs_color`.
Without the colour attribute of its mode the light SHALL have neither `hue` nor `saturation`.

#### Scenario: Colour as xy

- **WHEN** `light.kitchen` is on with the colour mode `xy`, `xy_color` 0.35 and 0.35, and no `hs_color`
- **THEN** the light has the hue 38 and the saturation 33

#### Scenario: Colour as rgb

- **WHEN** `light.kitchen` is on with the colour mode `rgb`, `rgb_color` 0, 0 and 255, and no `hs_color`
- **THEN** the light has the hue 240 and the saturation 255

### Requirement: The colour temperature is a percentage of the range of the light

While `color_mode` is `color_temp` and Home Assistant gives `color_temp_kelvin`, the light SHALL
have `color_temperature`: the position of that value in the range of the light in percent,
rounded, from `max_color_temp_kelvin`, 0 and the coldest colour, to `min_color_temp_kelvin`, 100
and the warmest. The position SHALL be measured in mireds (one million divided by kelvin). A
value outside the range SHALL count as its nearest end. The light SHALL then have neither `hue`
nor `saturation`.

#### Scenario: Colour temperature within the range

- **WHEN** `light.kitchen` is on with the colour mode `color_temp`, `color_temp_kelvin` 3000, `min_color_temp_kelvin` 2202 and `max_color_temp_kelvin` 4000
- **THEN** the light has the colour temperature 41, and no hue or saturation

#### Scenario: Value above the range

- **WHEN** the same light reports `color_temp_kelvin` 5000
- **THEN** the light has the colour temperature 0

#### Scenario: Light that is off

- **WHEN** `light.kitchen` is off and Home Assistant gives no value for `color_temp_kelvin`
- **THEN** the light has no colour temperature

### Requirement: A light without a range has the range from 2000 to 6535 kelvin

When a light has no `min_color_temp_kelvin` and `max_color_temp_kelvin`, or the maximum is not
above the minimum, the driver SHALL use the range from 2000 to 6535 kelvin for it, for the
reported colour temperature and for the command.

#### Scenario: No range

- **WHEN** `light.kitchen` is on with the colour mode `color_temp` and `color_temp_kelvin` 2702, without a range
- **THEN** the light has the colour temperature 63

### Requirement: Other colour modes give no colour

While `color_mode` is `brightness`, `onoff`, `unknown`, any other mode not named in this
capability, or not given, as while the light is off, the light SHALL have none of the attributes
`hue`, `saturation` and `color_temperature`.

#### Scenario: Colour light switched off

- **GIVEN** `light.kitchen` was on with a hue and a saturation
- **WHEN** it is switched off in Home Assistant, which then gives no colour mode
- **THEN** the change reported for it has the state `OFF` and no hue, saturation or colour temperature

### Requirement: A change of a light is reported with its state and attributes

For a state change that Home Assistant reports for a light, the driver SHALL report a change of
the light with its new state and its brightness, hue, saturation and colour temperature as this
capability defines them. The answers to a request for the available entities and for the entity
states SHALL hold the same attributes.

#### Scenario: Brightness changed in Home Assistant

- **GIVEN** `light.kitchen` is on with the colour mode `hs` and `hs_color` 120.0 and 75.0
- **WHEN** its brightness is set to 200 in Home Assistant
- **THEN** the Remote gets a change of `light.kitchen` with the brightness 200

### Requirement: A light with values that cannot be converted is not offered and not reported

A light SHALL be left out of the available entities and the entity states, and its change SHALL
NOT be reported, while a value this capability reads cannot be used: a state other than `on`,
`off`, `unavailable` and `unknown`; an `hs_color` without two values, or above 360 or 100 after
rounding; an `xy_color` without two or an `rgb_color` without three values.

#### Scenario: Colour with one value

- **GIVEN** `light.kitchen` is on with the colour mode `hs` and an `hs_color` with one value
- **WHEN** a Remote asks for the available entities
- **THEN** the answer does not hold `light.kitchen`

### Requirement: The command on calls turn_on

For the command `on` the driver SHALL call the service `turn_on` of the light, with the service
data that the parameters of the command give, as the following requirements define. One command
MAY give several parameters; they SHALL go into the one call. When the command gives none of
them, the service data SHALL be an empty object.

#### Scenario: Switching on

- **WHEN** a Remote sends the command `on` for `light.kitchen` without parameters
- **THEN** the driver calls `turn_on` of the domain `light` for `light.kitchen` with empty service data

### Requirement: The brightness of the command on is passed on

A parameter `brightness` that is a whole number from 0 to 255 SHALL be sent as `brightness` with
the same value in the service data of `turn_on`.

#### Scenario: Dimming

- **WHEN** a Remote sends the command `on` for `light.hallway` with the brightness 140
- **THEN** the driver calls `turn_on` with the service data `brightness` 140

### Requirement: The colour of the command on is sent as hs_color

When the command `on` has both a parameter `hue` that is a whole number from 0 to 360 and a
parameter `saturation` that is a whole number from 0 to 255, the driver SHALL send `hs_color` in
the service data of `turn_on`: the hue, and the saturation scaled to 0 to 100 and rounded down.

#### Scenario: Setting a colour

- **WHEN** a Remote sends the command `on` for `light.kitchen` with the hue 180 and the saturation 200
- **THEN** the driver calls `turn_on` with the service data `hs_color` 180 and 78

### Requirement: The colour temperature of the command on is sent in kelvin

A parameter `color_temperature` that is a whole number from 0 to 100 SHALL be sent as
`color_temp_kelvin` in the service data of `turn_on`: the value at that percentage of the range
of the light, measured in mireds and rounded, with the range the driver last read with the state
of the light. A whole number above 100 SHALL be answered with the result code 400
`BAD_REQUEST`, and no service SHALL be called.

#### Scenario: Half of the range of the light

- **GIVEN** `light.kitchen` has the range from 2202 to 4000 kelvin
- **WHEN** a Remote sends the command `on` for it with the colour temperature 50
- **THEN** the driver calls `turn_on` with the service data `color_temp_kelvin` 2840

#### Scenario: Warmest colour

- **GIVEN** `light.kitchen` has the range from 2202 to 4000 kelvin
- **WHEN** a Remote sends the command `on` for it with the colour temperature 100
- **THEN** the driver calls `turn_on` with the service data `color_temp_kelvin` 2202

#### Scenario: Light whose range is not known

- **GIVEN** the driver has not read a range for `light.hallway`
- **WHEN** a Remote sends the command `on` for it with the colour temperature 50
- **THEN** the driver calls `turn_on` with the service data `color_temp_kelvin` 3063

#### Scenario: Colour temperature out of range

- **WHEN** a Remote sends the command `on` for `light.kitchen` with the colour temperature 101
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: The command off calls turn_off

For the command `off` the driver SHALL call the service `turn_off` of the light, without service
data.

#### Scenario: Switching off

- **WHEN** a Remote sends the command `off` for `light.kitchen`
- **THEN** the driver calls `turn_off` of the domain `light` for `light.kitchen` without service data

### Requirement: The command toggle calls the toggle service

For the command `toggle` the driver SHALL call the toggle service of the light, without service
data, so that Home Assistant switches the light to the other state.

#### Scenario: Toggling a light that is on

- **GIVEN** `light.kitchen` is on
- **WHEN** a Remote sends the command `toggle` for it
- **THEN** Home Assistant switches `light.kitchen` off

### Requirement: Another command is rejected

A command for a light other than `on`, `off` and `toggle` SHALL be answered with the result code
400 `BAD_REQUEST` and a text that names the valid commands, and no service SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `dim_up` for `light.kitchen`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
