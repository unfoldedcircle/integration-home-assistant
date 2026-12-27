# sensor-entity Specification Delta

## MODIFIED Requirements

### Requirement: The display precision is read again for every answer with entities

The driver SHALL take the display precision of each entity from the display list of Home
Assistant, and SHALL read the list when `home-assistant-connection` defines it: without the Home Assistant component after each
connection and before each answer with the available entities. When the list cannot be read, the driver SHALL go on with the
precisions it read before, and with none if it has read none since it was started.

#### Scenario: Precision changed in Home Assistant

- **GIVEN** a Remote got `sensor.energy_total` with the option `decimals` 2
- **WHEN** the display precision is set to 1 in Home Assistant and the Remote asks for the available entities again
- **THEN** the sensor has the option `decimals` 1

#### Scenario: Home Assistant without the display list

- **GIVEN** a Home Assistant server that does not answer the request for the display list successfully
- **WHEN** a Remote asks for the available entities
- **THEN** the sensors are offered without the option `decimals`, except an amount of money, and with untranslated values

#### Scenario: The display list cannot be read after a wake-up

- **GIVEN** a Remote got `sensor.energy_total` with the option `decimals` 2, and was in standby
- **WHEN** the driver connects again, and Home Assistant does not answer the request for the display list successfully
- **THEN** the sensor keeps the option `decimals` 2

### Requirement: A changed language is used for the values that follow

When a Remote answers with another language while the driver is connected to Home Assistant, the
driver SHALL read the display list and the translations again in the new language. Values it
reports after that SHALL be in the new language. It SHALL NOT report the values of the sensors
again because of the change. Without the Home Assistant component, once the translations are read, the answer to the
next request of a Remote for entities or their states SHALL have every value in the new language.

#### Scenario: Language changed on the Remote

- **GIVEN** the language of the Remote was German, and the Remote now answers with `fr_FR`
- **WHEN** the state of `sensor.printer_status` changes afterwards
- **THEN** the driver has read the translations in the language `fr`, and reports the value in French

#### Scenario: Request after a changed language

- **GIVEN** no component, a Remote that uses `sensor.printer_status`, whose value it got in French, and that now answers with `de_DE`
- **WHEN** the driver has read the translations in the language `de`, and the Remote asks for the entity states
- **THEN** the Remote got no change because of the language, and the answer has the value in German
