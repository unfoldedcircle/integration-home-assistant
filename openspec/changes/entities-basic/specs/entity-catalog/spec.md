# entity-catalog Specification Delta

## ADDED Requirements

### Requirement: An attribute without a value is left out

Where the capability of an entity type says that an entity has no attribute, because Home Assistant gives no value for it, the driver SHALL
NOT report that attribute with a change, and SHALL NOT report it as `null` unless that capability says so. The entity states, and the
changes a Remote gets after a standby, SHALL then hold the last value the driver had for it, if there is one.

#### Scenario: Light switched off

- **GIVEN** a Remote that is subscribed to `light.hallway`, which is on with the brightness 128
- **WHEN** it is switched off in Home Assistant, which then gives no brightness
- **THEN** the change has the state `OFF` and no `brightness`

#### Scenario: Colour temperature after a colour

- **GIVEN** `light.kitchen` was on with a hue and a saturation, and shows a colour temperature now
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the answer has the colour temperature, and the last hue and saturation
