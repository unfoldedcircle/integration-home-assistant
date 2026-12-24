# cover-entity Specification Delta

## MODIFIED Requirements

### Requirement: A change of a cover is reported with its state and positions

When the entity changes in Home Assistant, the driver SHALL report what changed of the attributes
`state`, `position` and `tilt_position`, by the mappings above.
A change to a state that cannot be converted SHALL NOT be reported.

#### Scenario: Blind starts to open

- **GIVEN** a Remote that is awake and subscribed to `cover.living_room_blind`
- **WHEN** the blind starts to open in Home Assistant, at the position 20
- **THEN** the Remote gets a change with the attributes `state` `OPENING` and `position` 20

### Requirement: Another command for a cover is rejected

The driver SHALL answer a command for a cover that is not `open`, `close`, `stop` or `position`,
written in lower case, with the result code 501 `NOT_IMPLEMENTED`, and SHALL call no service. This
includes the tilt commands of the Integration API.

#### Scenario: Tilt command

- **WHEN** a Remote sends the command `tilt_up` for `cover.living_room_blind`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
