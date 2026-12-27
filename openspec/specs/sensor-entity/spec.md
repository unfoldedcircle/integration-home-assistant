# sensor-entity Specification

## Purpose

A sensor and a binary sensor of Home Assistant are offered to a Remote as an entity of the type
sensor. This capability defines the device class and the options of the entity, how its state,
value and unit are taken from Home Assistant, when a value is a number and when a text, how many
decimal places it is shown with, and how a text value is translated into the language of the
Remote. Which entities are offered, their identifier and name, and to whom a change is reported
are defined by `entity-catalog`; the requests to Home Assistant by `home-assistant-connection`.

## Requirements

### Requirement: A Home Assistant sensor is offered as a sensor without features

An entity of the domain `sensor` or `binary_sensor` SHALL be offered as a sensor. It SHALL have no
features. Its attributes SHALL be `state`, `value` and, where this capability defines one, `unit`.
Its device class and its options are defined by the following requirements.

#### Scenario: Temperature sensor

- **GIVEN** `sensor.living_room_temperature` has the state `23.5`, the device class `temperature` and the unit of measurement `°C`
- **WHEN** a Remote asks for the available entities, subscribes to the sensor and asks for the entity states
- **THEN** the sensor is offered without features, and has the state `ON`, the value 23.5 and the unit `°C`

### Requirement: The state of a sensor is ON unless Home Assistant has no value

The attribute `state` SHALL be `UNAVAILABLE` while the state of the Home Assistant entity is
`unavailable`, `UNKNOWN` while it is `unknown`, and `ON` for every other state, also for a binary
sensor that is `off`.

#### Scenario: Unavailable sensor

- **WHEN** `sensor.living_room_temperature` has the state `unavailable` in Home Assistant
- **THEN** the sensor has the state `UNAVAILABLE`

#### Scenario: Binary sensor that is off

- **WHEN** `binary_sensor.front_door` has the state `off` in Home Assistant
- **THEN** the sensor has the state `ON` and the value `off`

### Requirement: The value is null while Home Assistant has none

While the state of the Home Assistant entity is `unavailable` or `unknown`, the attribute `value`
SHALL be `null`, for a sensor and a binary sensor alike, so that a Remote does not keep showing
the last value.

#### Scenario: Unknown value

- **WHEN** `sensor.living_room_temperature` has the state `unknown` in Home Assistant
- **THEN** the sensor has the state `UNKNOWN` and the value `null`

### Requirement: A sensor counts as numeric by the rules of Home Assistant

A sensor SHALL count as numeric when it has a state class, a unit of measurement, a display
precision in Home Assistant, or a numeric device class. A sensor with the device class `date`,
`enum`, `timestamp` or `uptime` SHALL never count as numeric. The numeric device classes are the
sensor device classes of Home Assistant the driver knows, all but these four; a device class it
does not know SHALL NOT count. A binary sensor SHALL never count as numeric.

#### Scenario: Unit of measurement

- **WHEN** `sensor.energy_total` has the unit of measurement `kWh` and no device class
- **THEN** it counts as numeric

#### Scenario: Enumeration with a unit

- **WHEN** `sensor.washer_program` has the device class `enum` and a unit of measurement
- **THEN** it does not count as numeric

#### Scenario: Device class the driver does not know

- **WHEN** `sensor.router_firmware` has the device class `firmware` and nothing else that makes it numeric
- **THEN** it does not count as numeric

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

### Requirement: The value of any other sensor is sent as text

For a sensor that does not count as numeric, the attribute `value` SHALL be the state of the Home
Assistant entity as text, also when the text looks like a number.

#### Scenario: Version number

- **WHEN** `sensor.router_firmware` has the state `1.10` and neither a unit, a state class, a display precision nor a device class
- **THEN** the value is the text `1.10`

#### Scenario: Enumeration with a digit

- **WHEN** `sensor.washer_program` has the device class `enum` and the state `1`
- **THEN** the value is the text `1`

### Requirement: The unit is the unit of measurement of Home Assistant

The attribute `unit` of a sensor of the domain `sensor` SHALL be the attribute
`unit_of_measurement` of the Home Assistant entity, unchanged. A sensor without that attribute
SHALL have no `unit`.

#### Scenario: Unit of a power sensor

- **WHEN** `sensor.heater_power` has the state `1234.5`, the device class `power` and the unit of measurement `W`
- **THEN** the sensor has the value 1234.5 and the unit `W`

### Requirement: Seven device classes of Home Assistant are taken over

A sensor with the Home Assistant device class `battery`, `current`, `energy`, `humidity`,
`power`, `temperature` or `voltage` SHALL have the device class of the same name, and no option
for a label or a unit.

#### Scenario: Battery

- **WHEN** `sensor.remote_battery` has the device class `battery` and the unit of measurement `%`
- **THEN** the sensor is offered with the device class `battery` and the unit `%`

### Requirement: A point in time and a date are sent as Home Assistant gives them

A sensor with the Home Assistant device class `timestamp` or `date` SHALL have the device class
of the same name, and one with the device class `uptime` the device class `timestamp`. Its value
SHALL be the state of the Home Assistant entity as text, unchanged, for the Remote to format. It
SHALL have no option `decimals`.

#### Scenario: Timestamp

- **WHEN** `sensor.next_backup` has the device class `timestamp` and the state `2026-11-15T04:23:31+00:00`
- **THEN** the sensor has the device class `timestamp` and the value `2026-11-15T04:23:31+00:00` as text

#### Scenario: Uptime

- **WHEN** `sensor.router_uptime` has the device class `uptime` and the state `2026-11-01T10:00:00+00:00`
- **THEN** the sensor has the device class `timestamp` and that value as text

#### Scenario: Date

- **WHEN** `sensor.next_collection` has the device class `date` and the state `2026-11-15`
- **THEN** the sensor has the device class `date` and the value `2026-11-15` as text

### Requirement: A time span is a duration when the Remote knows its unit

A sensor with the Home Assistant device class `duration` and the unit of measurement `ms`, `s`,
`min`, `h` or `d` SHALL have the device class `duration`, its value as a number in that unit, and
the unit in the attribute `unit`. With another unit or without one it SHALL be a custom sensor.

#### Scenario: Seconds

- **WHEN** `sensor.filter_time_left` has the device class `duration`, the unit of measurement `s` and the state `673492`
- **THEN** the sensor has the device class `duration`, the value 673492 and the unit `s`

#### Scenario: Unit the Remote does not know

- **WHEN** `sensor.pulse_width` has the device class `duration` and the unit of measurement `μs`
- **THEN** the sensor has the device class `custom` and the label `Duration`

### Requirement: Every other sensor is a custom sensor with a label and a unit

A sensor of the domain `sensor` with any other device class, or without one, SHALL have the device
class `custom`. Its option `custom_unit` SHALL be the unit of measurement of the Home Assistant
entity, if it has one. Its option `custom_label` SHALL be the Home Assistant device class with
every underscore replaced by a space and a capital first letter; without a device class it SHALL
have no label.

#### Scenario: Atmospheric pressure

- **WHEN** `sensor.barometer` has the device class `atmospheric_pressure`, the unit of measurement `hPa` and the state `1013.25`
- **THEN** the sensor has the device class `custom`, the label `Atmospheric pressure`, the custom unit `hPa`, the value 1013.25 and the unit `hPa`

#### Scenario: No device class

- **WHEN** `sensor.generic` has the unit of measurement `units` and no device class
- **THEN** the sensor has the device class `custom`, the custom unit `units` and no label

### Requirement: An amount of money is a custom sensor shown with two decimal places

A sensor with the Home Assistant device class `monetary` SHALL be a custom sensor with the label
`Monetary` and its currency, the unit of measurement, as custom unit. Without a display precision
in Home Assistant its option `decimals` SHALL be 2.

#### Scenario: Energy cost

- **WHEN** `sensor.energy_cost` has the device class `monetary`, the unit of measurement `CHF`, the state `0.0431179733276392` and no display precision
- **THEN** the sensor has the device class `custom`, the custom unit `CHF`, the option `decimals` 2 and the value 0.0431179733276392

#### Scenario: Display precision of Home Assistant

- **WHEN** the same sensor has a display precision of 3 in Home Assistant
- **THEN** its option `decimals` is 3

### Requirement: The display precision of Home Assistant is the option decimals

A sensor of the domain `sensor` with a display precision in Home Assistant SHALL have the option
`decimals` with that number, and 6 for a higher one. Without a display precision it SHALL have no
option `decimals`, except for an amount of money. A binary sensor, and a sensor with the device
class `timestamp` or `date`, SHALL never have the option.

#### Scenario: Two decimal places

- **WHEN** `sensor.energy_total` has a display precision of 2 in Home Assistant
- **THEN** its option `decimals` is 2

#### Scenario: Precision above the maximum

- **WHEN** `sensor.energy_total` has a display precision of 8 in Home Assistant
- **THEN** its option `decimals` is 6

#### Scenario: No precision

- **WHEN** `sensor.energy_total` has no display precision in Home Assistant
- **THEN** it has no option `decimals`

### Requirement: The display precision is read again for every answer with entities

The driver SHALL take the display precision of each entity from the display list of Home
Assistant, which `home-assistant-connection` defines. It SHALL read the list after it has
authenticated and again before each answer to a request for the available entities or the entity
states. When the list cannot be read, the driver SHALL go on with the precisions it read before,
and with none if it has read none since it started to connect.

#### Scenario: Precision changed in Home Assistant

- **GIVEN** a Remote got `sensor.energy_total` with the option `decimals` 2
- **WHEN** the display precision is set to 1 in Home Assistant and the Remote asks for the available entities again
- **THEN** the sensor has the option `decimals` 1

#### Scenario: Home Assistant without the display list

- **GIVEN** a Home Assistant server that does not answer the request for the display list successfully
- **WHEN** a Remote asks for the available entities
- **THEN** the sensors are offered without the option `decimals`, except an amount of money, and with untranslated values

### Requirement: A binary sensor has the device class binary and its Home Assistant class as unit

An entity of the domain `binary_sensor` SHALL have the device class `binary` and no options. Its
value SHALL be the state of the Home Assistant entity as text, `on` or `off`, untranslated. Its
attribute `unit` SHALL be the device class of the Home Assistant entity in lower case; without a
device class, or with the device class `none`, it SHALL have no `unit`.

#### Scenario: Door sensor

- **WHEN** `binary_sensor.front_door` has the state `on` and the device class `door`
- **THEN** the sensor has the device class `binary`, the state `ON`, the value `on` and the unit `door`

#### Scenario: Binary sensor without a device class

- **WHEN** `binary_sensor.generic` has the state `off` and no device class
- **THEN** the sensor has the device class `binary`, the value `off` and no unit

#### Scenario: Display precision of a binary sensor

- **WHEN** `binary_sensor.front_door` has a display precision in Home Assistant
- **THEN** it has no options

### Requirement: A text value is translated as Home Assistant shows it

A text value of a sensor of the domain `sensor` SHALL be replaced by the text Home Assistant has
for that state, looked up in this order: the translation of the entity in its integration, when
the display list names a translation key for it; the translation of its device class; the
translation for a sensor without a device class. Without any of them, or with an empty text, the
value SHALL be sent as it is.

#### Scenario: Translation of the device class

- **GIVEN** Home Assistant has the text "Leerlauf" for the state `idle` of the device class `enum`
- **WHEN** `sensor.printer_status` has the device class `enum` and the state `idle`
- **THEN** the value is the text `Leerlauf`

#### Scenario: Translation of the integration first

- **GIVEN** the display list names a translation key for `sensor.vacuum_error`, and its integration has the text "Sensor blockiert" for the state `sensor_blocked`
- **WHEN** `sensor.vacuum_error` has the state `sensor_blocked`
- **THEN** the value is the text `Sensor blockiert`

#### Scenario: State without a translation

- **WHEN** `sensor.vacuum_error` has a state for which Home Assistant has no text
- **THEN** the value is the state as Home Assistant gives it

### Requirement: Numbers, dates and binary sensors are not translated

The driver SHALL NOT translate a value that is a number or `null`, the value of a sensor with the
Home Assistant device class `date`, `timestamp` or `uptime`, or the value of a binary sensor: the
Remote formats and translates these.

#### Scenario: Date that has a translation by accident

- **GIVEN** Home Assistant has a text for the state `2026-11-15`
- **WHEN** `sensor.next_collection` has the device class `date` and the state `2026-11-15`
- **THEN** the value is `2026-11-15`

#### Scenario: Binary sensor

- **GIVEN** Home Assistant has a text for the state `on`
- **WHEN** `binary_sensor.front_door` has the state `on`
- **THEN** the value is `on`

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

### Requirement: The language code of the Remote is turned into a Home Assistant language

The driver SHALL take the part of the language code before an underscore or a hyphen, in lower
case, as the Home Assistant language, with these exceptions: `en` with the country `GB` is
`en-GB`, `pt` with `BR` is `pt-BR`, `es` with `419` is `es-419`, `zh` with `TW`, `HK` or `MO` is
`zh-Hant` and every other `zh` is `zh-Hans`, and `no` is `nb`. An empty language SHALL be `en`.

#### Scenario: Language with a country

- **WHEN** the Remote has the language code `en_US`
- **THEN** the Home Assistant language is `en`

#### Scenario: Regional variant

- **WHEN** the Remote has the language code `en_GB`
- **THEN** the Home Assistant language is `en-GB`

#### Scenario: Norwegian

- **WHEN** the Remote has the language code `no_NO`
- **THEN** the Home Assistant language is `nb`

### Requirement: A changed language is used for the values that follow

When a Remote answers with another language while the driver is connected to Home Assistant, the
driver SHALL read the display list and the translations again in the new language. Values it
reports after that SHALL be in the new language. It SHALL NOT report the values of the sensors
again because of the change.

#### Scenario: Language changed on the Remote

- **GIVEN** the language of the Remote was German, and the Remote now answers with `fr_FR`
- **WHEN** the state of `sensor.printer_status` changes afterwards
- **THEN** the driver has read the translations in the language `fr`, and reports the value in French

### Requirement: Without translations the values are sent as Home Assistant gives them

When Home Assistant does not give the display list, the driver SHALL NOT read translations and
SHALL send text values untranslated. When it gives the display list but not the translations, the
driver SHALL use the display precisions and send text values untranslated.

#### Scenario: Translations cannot be read

- **GIVEN** Home Assistant answers the display list and fails the request for the translations
- **WHEN** `sensor.printer_status` has the state `idle`
- **THEN** the value is the text `idle`, and sensors with a display precision have the option `decimals`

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
