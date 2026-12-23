# switch-entity Specification Delta

## MODIFIED Requirements

### Requirement: Another command for a switch is rejected

The driver SHALL answer a command for a switch that is not `on`, `off` or `toggle`, written in
lower case, with the result code 501 `NOT_IMPLEMENTED`, and SHALL call no service.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `dim` for `switch.desk_lamp`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

### Requirement: A switch is offered with the feature toggle

An entity of the domains `switch` and `input_boolean` SHALL be offered as a switch with the one
listed feature `toggle`, next to the feature `on_off` that every switch has. It SHALL have no
options, and the attribute `state` as its only attribute.

#### Scenario: Switch of Home Assistant

- **GIVEN** Home Assistant has the entity `switch.desk_lamp` with the state `on`
- **WHEN** a Remote asks for the available entities, and for the entity states after it subscribed
- **THEN** the switch `switch.desk_lamp` lists the feature `toggle`, has no options, and has the one attribute `state`
