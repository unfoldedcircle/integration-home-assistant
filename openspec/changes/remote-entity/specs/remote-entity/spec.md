# remote-entity Specification Delta

## MODIFIED Requirements

### Requirement: The state is the only attribute of a remote

The remote SHALL have the attribute `state`: `ON` for the state `on` of Home Assistant, `OFF` for
`off`, `UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`. It SHALL have no other
attribute: the activities of a Home Assistant remote are not passed on. A remote with another
state is left out, as `entity-catalog` defines for an entity that cannot be converted.

#### Scenario: Remote that is on

- **GIVEN** `remote.office_tv` has the state `on` and a current activity in Home Assistant
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the remote has the one attribute `state` with the value `ON`

#### Scenario: Unknown state

- **WHEN** `remote.office_tv` has the state `unknown` in Home Assistant
- **THEN** the remote has the state `UNKNOWN`

#### Scenario: Another state

- **GIVEN** Home Assistant returns `remote.office_tv` with the state `playing`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer does not hold `remote.office_tv`

### Requirement: The command send_cmd_sequence calls send_command once with the list

For the command `send_cmd_sequence` the driver SHALL call the service `send_command` once, with
the list of the parameter `sequence`, unchanged and in its order, as `command` in the service
data. It SHALL NOT call the service once for each command. A list without entries SHALL
be answered with 400 `BAD_REQUEST`.

#### Scenario: Three commands

- **WHEN** a Remote sends the command `send_cmd_sequence` for `remote.office_tv` with the sequence `power_on`, `input_hdmi1`, `volume_up`
- **THEN** the driver calls `send_command` once, with the service data `command` holding these three texts in that order

#### Scenario: Empty list

- **WHEN** a Remote sends the command `send_cmd_sequence` with a sequence without entries
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: Repeat, delay and hold are sent in the units of Home Assistant

With `send_cmd` and `send_cmd_sequence`, the parameter `repeat` SHALL be sent as `num_repeats`, at most 100. `delay` and `hold`, in
milliseconds, SHALL be sent as `delay_secs` and `hold_secs` in seconds, at most 10. A parameter the command does not have, a `repeat` of 0 or 1 and a `hold` of 0 SHALL
NOT be sent: Home Assistant then sends the command once, without holding it. A `repeat`, `delay` or `hold` that is no whole number of 0 or more SHALL be answered with
400 `BAD_REQUEST`.

#### Scenario: A command with all three

- **WHEN** a Remote sends `send_cmd` with the command `volume_up`, `repeat` 2, `delay` 500 and `hold` 1000
- **THEN** the service data holds `command` `volume_up`, `num_repeats` 2, `delay_secs` 0.5 and `hold_secs` 1.0

#### Scenario: A sequence with all three

- **WHEN** a Remote sends `send_cmd_sequence` with two commands, `repeat` 3, `delay` 250 and `hold` 500
- **THEN** the service data holds the two commands, `num_repeats` 3, `delay_secs` 0.25 and `hold_secs` 0.5

#### Scenario: A command without them

- **WHEN** a Remote sends `send_cmd` with the command `power_on` and no other parameter
- **THEN** the service data holds `command` only

#### Scenario: A delay of zero

- **WHEN** a Remote sends `send_cmd` with the command `power_on` and `delay` 0
- **THEN** the service data holds `delay_secs` 0.0

#### Scenario: Above the limit

- **WHEN** a Remote sends `send_cmd` with the command `volume_up` and `hold` 60000
- **THEN** the service data holds `hold_secs` 10.0

#### Scenario: A repeat of zero

- **WHEN** a Remote sends `send_cmd` with the command `volume_up` and `repeat` 0
- **THEN** the service data holds `command` only

#### Scenario: Negative repeat

- **WHEN** a Remote sends `send_cmd` with the command `volume_up` and `repeat` -1
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: A send command without a usable command is rejected

The driver SHALL answer with the result code 400 `BAD_REQUEST`, and call no service, a `send_cmd`
without parameters, without the parameter `command`, with a `command` that is not a text, or
with a `command` that is empty or only white space; and a `send_cmd_sequence` without parameters,
without the parameter `sequence`, or with a `sequence` that is not a list of texts.

#### Scenario: Command of white space

- **WHEN** a Remote sends `send_cmd` for `remote.office_tv` with the command " "
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Command that is a number

- **WHEN** a Remote sends `send_cmd` with the command 123
- **THEN** the command is answered with 400 `BAD_REQUEST`

#### Scenario: Sequence that is a text

- **WHEN** a Remote sends `send_cmd_sequence` with the sequence "power_on"
- **THEN** the command is answered with 400 `BAD_REQUEST`

### Requirement: The command stop_send and unknown commands are rejected

The command `stop_send` SHALL be answered with the result code 501 `NOT_IMPLEMENTED`, and so SHALL a
command that is none of `on`, `off`, `toggle`, `send_cmd` and `send_cmd_sequence`. No service
SHALL be called.

#### Scenario: Stop sending

- **WHEN** a Remote sends the command `stop_send` for `remote.office_tv`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `learn` for `remote.office_tv`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`
