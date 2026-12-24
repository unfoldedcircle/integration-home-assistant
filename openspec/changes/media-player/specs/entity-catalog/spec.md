# entity-catalog Specification Delta

## MODIFIED Requirements

### Requirement: New, changed and removed entities are told at once

When Home Assistant reports an entity the driver does not offer yet, or one whose name, features, device class or options have
changed, the driver SHALL send its definition to each awake Remote. When an entity is removed or gets another identifier, the
driver SHALL tell them so. A Remote in standby SHALL be told after its wake-up, and one whose firmware does not know these messages
with its next request.
Changed features of a media player SHALL be told as `media-player-entity` defines.

#### Scenario: New scene

- **GIVEN** no component, and a Remote that is awake
- **WHEN** `scene.movie_night` is added to Home Assistant
- **THEN** the Remote gets the definition of the new button

#### Scenario: Entity removed and added again

- **GIVEN** a Remote that uses `switch.desk_lamp`
- **WHEN** the entity is removed from Home Assistant, and added again later
- **THEN** the Remote is told that it is gone, later gets its definition again, and can use it as before

#### Scenario: New name

- **GIVEN** `switch.desk_lamp` with the friendly name "Lamp"
- **WHEN** the friendly name is changed to "Desk"
- **THEN** the Remote gets the definition with the new name
