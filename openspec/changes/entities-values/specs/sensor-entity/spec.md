# sensor-entity Specification Delta

## MODIFIED Requirements

### Requirement: The translations are in the language of the Remote

The driver SHALL ask a Remote for its localisation settings when the Remote connects to the
driver and each time the Remote asks the driver to connect, and SHALL ask Home Assistant for the
translations in the language of the answer, its `language_code`. Until a Remote has answered
with a language code that is not empty, the language SHALL be English. With several Remotes it
SHALL be the one of the Remote that is awake and connected last.

#### Scenario: German Remote

- **GIVEN** a Remote that answers with the language code `de_CH`
- **WHEN** the driver reads the translations from Home Assistant
- **THEN** it asks for them in the language `de`

#### Scenario: No answer yet

- **GIVEN** no Remote has answered with its localisation settings
- **WHEN** the driver reads the translations from Home Assistant
- **THEN** it asks for them in the language `en`

#### Scenario: Two Remotes

- **GIVEN** a Remote with the language code `de_DE`, and one with `fr_FR` that connected later and is awake
- **WHEN** the driver reads the translations from Home Assistant
- **THEN** it asks for them in the language `fr`

### Requirement: A Home Assistant sensor is offered as a sensor without features

An entity of the domain `sensor` or `binary_sensor` SHALL be offered as a sensor. It SHALL have no
features. Its attributes SHALL be `state`, `value` and, where this capability defines one, `unit`.
Its device class and its options are defined by the following requirements.

#### Scenario: Temperature sensor

- **GIVEN** `sensor.living_room_temperature` has the state `23.5`, the device class `temperature` and the unit of measurement `°C`
- **WHEN** a Remote asks for the available entities, subscribes to the sensor and asks for the entity states
- **THEN** the sensor is offered without features, and has the state `ON`, the value 23.5 and the unit `°C`

### Requirement: The value of a numeric sensor is sent as a number

For a numeric sensor whose state is a finite number, the attribute `value` SHALL be a JSON number,
rounded to 15 significant digits to remove floating point artifacts. A state that is not a finite number SHALL be sent as text, as
Home Assistant gives it.

#### Scenario: Floating point artifact

- **WHEN** `sensor.calculated_ratio` has a state class and the state `1.499999999999997`
- **THEN** the value is the number 1.5

#### Scenario: Whole number

- **WHEN** `sensor.living_room_temperature` has the device class `temperature` and the state `23.0`
- **THEN** the value is the number 23, which may be written `23.0`

#### Scenario: State that is no number

- **WHEN** `sensor.living_room_temperature` has the device class `temperature` and the state `n/a`
- **THEN** the value is the text `n/a`

### Requirement: A change of a sensor is reported with its state, value and unit

For a state change that Home Assistant reports for a sensor or a binary sensor, the driver SHALL
report what changed of its state, its value and its unit as this capability
defines them, with the display precisions and the translations it has at that moment. The answer
to a request for the entity states SHALL hold the same attributes.

#### Scenario: New measurement

- **WHEN** `sensor.heater_power`, with the device class `power` and the unit of measurement `W`, changes to the state `1234.5` in Home Assistant
- **THEN** the Remote has the state `ON`, the value 1234.5 and the unit `W` for it

#### Scenario: Sensor becomes unavailable

- **WHEN** `sensor.heater_power` changes to the state `unavailable` in Home Assistant
- **THEN** the Remote gets a change with the state `UNAVAILABLE` and the value `null`

### Requirement: A command to a sensor is rejected

A sensor has no commands. The driver SHALL answer a command of a Remote for a sensor with the
result code 501 `NOT_IMPLEMENTED`, and SHALL call no service of Home Assistant.

#### Scenario: Command for a sensor

- **GIVEN** the driver is connected to Home Assistant
- **WHEN** a Remote sends a command for `sensor.living_room_temperature`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
