# select-entity Specification

## Purpose

A select of the Remote is a choice of one option out of a list. This capability defines how a
Home Assistant select or input select becomes a select entity: its list of options, the option
and the state it reports, and the Home Assistant service each command calls. Which entities are
offered, their identifier and their name are defined by `entity-catalog`, the service call
itself by `home-assistant-connection`.

## Requirements

### Requirement: A select is offered without features and with a list icon

An entity of the domains `select` and `input_select` SHALL be offered as a select. It SHALL list
no features and SHALL have no device class and no options of the entity type. Its icon SHALL be
`uc:list-dropdown`. Its attributes are defined by the following requirements.

#### Scenario: Input select of Home Assistant

- **GIVEN** Home Assistant has the entity `input_select.scene_mode`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the select `input_select.scene_mode`, without features, with the icon `uc:list-dropdown`

### Requirement: The list of options is that of Home Assistant

The select SHALL have the attribute `options` with the value of the attribute `options` of the
Home Assistant entity, unchanged and in its order. A Home Assistant entity without that attribute
SHALL give a select without the attribute `options`.

#### Scenario: Four options

- **GIVEN** `select.hdmi_input` has the options "HDMI 1", "AV Receiver", "HDMI 3" and "HDMI 4" in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the select has the attribute `options` with these four texts in that order

#### Scenario: No list in Home Assistant

- **GIVEN** `select.hdmi_input` has no attribute `options` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the select has no attribute `options`

### Requirement: The current option is the state of Home Assistant

The select SHALL have the attribute `current_option` with the state of the Home Assistant entity
as text, unchanged. While that state is `unavailable` or `unknown`, the select SHALL have no
attribute `current_option`.

#### Scenario: Selected option

- **WHEN** `select.hdmi_input` has the state "AV Receiver" in Home Assistant
- **THEN** the select has the current option "AV Receiver"

#### Scenario: Unavailable

- **WHEN** `select.hdmi_input` has the state `unavailable` in Home Assistant
- **THEN** the select has no current option

### Requirement: The state tells whether the current option is one of the options

The select SHALL have the state `UNAVAILABLE` while the state in Home Assistant is `unavailable`,
and `UNKNOWN` while it is `unknown`. With any other state in Home Assistant, the select SHALL
have the state `ON` when that state is one of the texts in the list of options, and `UNKNOWN`
when it is not or when there is no list.

#### Scenario: Option of the list

- **WHEN** an input select with the options "Option 1" and "Option 2" has the state "Option 1"
- **THEN** the select has the state `ON`

#### Scenario: Option that is not in the list

- **WHEN** an input select with the options "Option 1" and "Option 2" has the state "Option 3"
- **THEN** the select has the state `UNKNOWN` and the current option "Option 3"

#### Scenario: Unavailable in Home Assistant

- **WHEN** the input select has the state `unavailable`
- **THEN** the select has the state `UNAVAILABLE`

### Requirement: A changed option and a changed list are reported

When Home Assistant reports a change of a select or an input select, be it its selected option,
its list of options or its availability, the driver SHALL report the change to a Remote with the
attributes as the requirements above define them. Who gets the change is defined by
`entity-catalog`.

#### Scenario: Another option is selected in Home Assistant

- **GIVEN** `select.hdmi_input` has the option "AV Receiver" selected
- **WHEN** "HDMI 1" is selected in Home Assistant
- **THEN** the Remote gets a change of `select.hdmi_input` with the state `ON` and the current option "HDMI 1"

#### Scenario: The list is changed in Home Assistant

- **GIVEN** `input_select.scene_mode` has the options "Day" and "Night"
- **WHEN** the option "Movie" is added to it in Home Assistant
- **THEN** the Remote gets a change of `input_select.scene_mode` whose `options` are "Day", "Night" and "Movie"

### Requirement: A select command calls the service of the same name

For the commands `select_option`, `select_first`, `select_last`, `select_next` and
`select_previous` the driver SHALL call the service of the same name, in the domain of the entity
identifier: `select` or `input_select`.

#### Scenario: First option of an input select

- **WHEN** a Remote sends the command `select_first` for `input_select.scene_mode`
- **THEN** the driver calls the service `select_first` of the domain `input_select` for that entity, without service data

#### Scenario: Last option of a select

- **WHEN** a Remote sends the command `select_last` for `select.hdmi_input`
- **THEN** the driver calls the service `select_last` of the domain `select` for that entity

### Requirement: The option and the cycle parameter are sent as service data

For `select_option`, `select_next` and `select_previous` the driver SHALL send the parameters of
the command as the service data: `option`, the option to select, and `cycle`, whether the
selection wraps around at the end of the list. `select_next` and `select_previous` without
parameters SHALL be sent without service data. `select_first` and `select_last` SHALL always be
sent without service data.

#### Scenario: Select an option

- **WHEN** a Remote sends the command `select_option` for `select.hdmi_input` with the option "HDMI 3"
- **THEN** the driver calls `select_option` with the service data `option` "HDMI 3"

#### Scenario: Next option without wrapping around

- **WHEN** a Remote sends the command `select_next` for `select.hdmi_input` with `cycle` false
- **THEN** the driver calls `select_next` with the service data `cycle` false

#### Scenario: Next option without a parameter

- **WHEN** a Remote sends the command `select_next` for `select.hdmi_input` without parameters
- **THEN** the driver calls `select_next` without service data

### Requirement: The command select_option needs an option

The command `select_option` without the parameter `option` SHALL be answered with the result
code 400 `BAD_REQUEST`, and no service SHALL be called: Home Assistant refuses the call without
an option.

#### Scenario: No option

- **WHEN** a Remote sends the command `select_option` for `select.hdmi_input` without an option
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

### Requirement: An unknown select command is rejected

A command for a select that is none of the five commands SHALL be answered with the result code
400 `BAD_REQUEST`, and no service SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `toggle` for `select.hdmi_input`
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant
