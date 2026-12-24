# select-entity Specification Delta

## ADDED Requirements

### Requirement: A select command with a parameter of the wrong type is refused

A command with an `option` that is no text, or a `cycle` that is no boolean, SHALL be answered with the result code 400 `BAD_REQUEST`, and no service
SHALL be called.

#### Scenario: Cycle as text

- **WHEN** a Remote sends the command `select_next` for `select.hdmi_input` with `cycle` "false", a text
- **THEN** the command is answered with 400 `BAD_REQUEST`, and nothing is sent to Home Assistant

## MODIFIED Requirements

### Requirement: A changed option and a changed list are reported

When Home Assistant reports a change of a select or an input select, be it its selected option,
its list of options or its availability, the driver SHALL report the attributes that changed to a Remote,
as the requirements above define them. Who gets the change is defined by
`entity-catalog`.

#### Scenario: Another option is selected in Home Assistant

- **GIVEN** `select.hdmi_input` has the option "AV Receiver" selected
- **WHEN** "HDMI 1" is selected in Home Assistant
- **THEN** the Remote gets a change of `select.hdmi_input` with the state `ON` and the current option "HDMI 1"

#### Scenario: The list is changed in Home Assistant

- **GIVEN** `input_select.scene_mode` has the options "Day" and "Night"
- **WHEN** the option "Movie" is added to it in Home Assistant
- **THEN** the Remote gets a change of `input_select.scene_mode` whose `options` are "Day", "Night" and "Movie"

### Requirement: The list of options is that of Home Assistant

The select SHALL have the attribute `options` with the value of the attribute `options` of the
Home Assistant entity, its texts unchanged and in their order. A Home Assistant entity without that attribute
SHALL give a select without the attribute `options`.

#### Scenario: Four options

- **GIVEN** `select.hdmi_input` has the options "HDMI 1", "AV Receiver", "HDMI 3" and "HDMI 4" in Home Assistant
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the select has the attribute `options` with these four texts in that order

#### Scenario: No list in Home Assistant

- **GIVEN** `select.hdmi_input` has no attribute `options` in Home Assistant
- **WHEN** a Remote that uses it asks for the entity states
- **THEN** the select has no attribute `options`

### Requirement: The option and the cycle parameter are sent as service data

For `select_option` the driver SHALL send the service data `option`, the option to select. For `select_next` and `select_previous` it SHALL send
`cycle`, whether the selection wraps around at the end of the list: the value of the command, or true when the command has none.
`select_first` and `select_last` SHALL be sent without service data.

#### Scenario: Select an option

- **WHEN** a Remote sends the command `select_option` for `select.hdmi_input` with the option "HDMI 3"
- **THEN** the driver calls `select_option` with the service data `option` "HDMI 3"

#### Scenario: Next option without wrapping around

- **WHEN** a Remote sends the command `select_next` for `select.hdmi_input` with `cycle` false
- **THEN** the driver calls `select_next` with the service data `cycle` false

#### Scenario: Next option without a parameter

- **WHEN** a Remote sends the command `select_next` for `select.hdmi_input` without parameters
- **THEN** the driver calls `select_next` with the service data `cycle` true

### Requirement: An unknown select command is rejected

A command for a select that is none of the five commands SHALL be answered with the result code
501 `NOT_IMPLEMENTED`, and no service SHALL be called.

#### Scenario: Unknown command

- **WHEN** a Remote sends the command `toggle` for `select.hdmi_input`
- **THEN** the command is answered with 501 `NOT_IMPLEMENTED`, and nothing is sent to Home Assistant
