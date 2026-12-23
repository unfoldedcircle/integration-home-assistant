# remote-entity Specification

## Purpose

A remote of the Remote sends named commands to a device. This capability defines how a Home
Assistant remote becomes a remote entity: its features, the state it reports, and the Home
Assistant service each command calls, with the conversion of the repeat, delay and hold
parameters. Which entities are offered, their identifier and their name are defined by
`entity-catalog`, the service call itself by `home-assistant-connection`.

## Requirements

### Requirement: A remote is offered with the features send_cmd, on_off and toggle

An entity of the domain `remote` SHALL be offered as a remote with the features `send_cmd`,
`on_off` and `toggle`, whatever the Home Assistant entity says it supports. It SHALL NOT list the
feature `press_and_hold`, and SHALL have no device class.

#### Scenario: Remote of Home Assistant

- **GIVEN** Home Assistant has the entity `remote.office_tv`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the remote `remote.office_tv` with exactly the features `send_cmd`, `on_off` and `toggle`

### Requirement: A remote has no options

The remote SHALL have no options: no `simple_commands`, no `button_mapping` and no
`user_interface`. Home Assistant does not tell which commands a remote knows, so the driver
offers none: a user enters the name of a command on the Remote.

#### Scenario: No list of commands

- **GIVEN** Home Assistant has the entity `remote.office_tv`
- **WHEN** a Remote asks for the available entities
- **THEN** the remote `remote.office_tv` has no options

### Requirement: The state is the only attribute of a remote

The remote SHALL have the attribute `state`: `ON` for the state `on` of Home Assistant, `OFF` for
`off`, `UNAVAILABLE` for `unavailable` and `UNKNOWN` for `unknown`. It SHALL have no other
attribute: the activities of a Home Assistant remote are not passed on. A remote with another
state is left out, as `entity-catalog` defines for an entity that cannot be converted.

#### Scenario: Remote that is on

- **GIVEN** `remote.office_tv` has the state `on` and a current activity in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the remote has the one attribute `state` with the value `ON`

#### Scenario: Unknown state

- **WHEN** `remote.office_tv` has the state `unknown` in Home Assistant
- **THEN** the remote has the state `UNKNOWN`

#### Scenario: Another state

- **GIVEN** Home Assistant returns `remote.office_tv` with the state `playing`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer does not hold `remote.office_tv`

### Requirement: A changed state of a remote is reported

When Home Assistant reports that a remote was switched on or off, or became unavailable, the
driver SHALL report the change to a Remote with the attribute `state`. Who gets the change is
defined by `entity-catalog`.

#### Scenario: Remote is switched on

- **GIVEN** `remote.office_tv` is off
- **WHEN** it is switched on in Home Assistant
- **THEN** the Remote gets a change of `remote.office_tv` with the one attribute `state` `ON`

### Requirement: The commands on, off and toggle call the power services

For the command `on` the driver SHALL call the service `turn_on` of the remote, for `off` the
service `turn_off` and for `toggle` the service `toggle`, each without service data.

#### Scenario: On

- **WHEN** a Remote sends the command `on` for `remote.office_tv`
- **THEN** the driver calls the service `turn_on` of the domain `remote` for that entity, without service data

#### Scenario: Toggle

- **WHEN** a Remote sends the command `toggle` for `remote.office_tv`
- **THEN** the driver calls the service `toggle` without service data

### Requirement: The command send_cmd calls send_command with one command

For the command `send_cmd` the driver SHALL call the service `send_command` of the remote, with
the text of the parameter `command`, unchanged, as `command` in the service data.

#### Scenario: One command

- **WHEN** a Remote sends the command `send_cmd` for `remote.office_tv` with the command `power_on`
- **THEN** the driver calls `send_command` with the service data `command` `power_on`

### Requirement: The command send_cmd_sequence calls send_command once with the list

For the command `send_cmd_sequence` the driver SHALL call the service `send_command` once, with
the list of the parameter `sequence`, unchanged and in its order, as `command` in the service
data. It SHALL NOT call the service once for each command. A list without entries SHALL be sent
as it is.

#### Scenario: Three commands

- **WHEN** a Remote sends the command `send_cmd_sequence` for `remote.office_tv` with the sequence `power_on`, `input_hdmi1`, `volume_up`
- **THEN** the driver calls `send_command` once, with the service data `command` holding these three texts in that order

#### Scenario: Empty list

- **WHEN** a Remote sends the command `send_cmd_sequence` with a sequence without entries
- **THEN** the driver calls `send_command` with an empty list as `command`

### Requirement: Repeat, delay and hold are sent in the units of Home Assistant

With `send_cmd` and `send_cmd_sequence`, a parameter `repeat` that is a whole number of 0 or more
SHALL be sent as `num_repeats`, unchanged. The parameters `delay` and `hold`, whole numbers of 0
or more in milliseconds, SHALL be sent as `delay_secs` and `hold_secs` in seconds: the value
divided by 1000. A parameter the command does not have SHALL NOT be sent, so that Home Assistant
uses its own default.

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

### Requirement: A send command without a usable command is rejected

The driver SHALL answer with the result code 400 `BAD_REQUEST`, and call no service, a `send_cmd`
without parameters, without the parameter `command`, with a `command` that is not a text, or
with a `command` that is empty or only white space; and a `send_cmd_sequence` without parameters,
without the parameter `sequence`, or with a `sequence` that is not a list.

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

The command `stop_send` SHALL be answered with the result code 400 `BAD_REQUEST`, and so SHALL a
command that is none of `on`, `off`, `toggle`, `send_cmd` and `send_cmd_sequence`. No service
SHALL be called.

#### Scenario: Stop sending

- **WHEN** a Remote sends the command `stop_send` for `remote.office_tv`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `learn` for `remote.office_tv`
- **THEN** the command is answered with 400 `BAD_REQUEST`
