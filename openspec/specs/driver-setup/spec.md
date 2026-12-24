# driver-setup Specification

## Purpose

The setup is how a user gives the driver the address of a Home Assistant server and an access
token, and changes the connection settings later. This capability defines when the driver needs
a setup, the pages of the setup with their fields, what the driver accepts as input, how a setup
ends, and what it does to the connection to Home Assistant. Where the settings are stored is
defined by `driver-configuration`, how the connection settings act by `connection-lifecycle`.

## Requirements

### Requirement: The driver metadata declares the introduction page

The metadata of the driver SHALL hold a setup data schema with a title and two settings, in this
order: `info`, a label with an explanatory text, and `expert`, a checkbox that is not ticked. A
Remote shows this page before it starts a setup, and sends the value of `expert` with the start.

#### Scenario: Metadata

- **WHEN** a Remote asks for the metadata of the driver
- **THEN** the setup data schema in the answer has the settings `info`, a label, and `expert`, a checkbox with the value false

### Requirement: The texts of the setup are sent in the languages the driver has

Every title, label and text of the introduction page and of the setup pages SHALL be sent as
texts by language, with all the translations the driver has. Every text SHALL have an English
version.

#### Scenario: Text without a translation

- **WHEN** a Remote set to a language the driver has no texts in shows a page
- **THEN** every text of the page is available in English

### Requirement: A setup starts when no other setup runs

The driver SHALL accept the start of a setup when it needs a setup, when it is configured, and
after a setup that ended with an error. It SHALL acknowledge the request and then send the first
page. A setup of a configured driver, with or without the mark of a reconfiguration, SHALL show
the same pages as a first setup, with the values in effect.

#### Scenario: First setup

- **GIVEN** a driver that needs a setup
- **WHEN** a Remote starts a setup
- **THEN** the request is acknowledged and the driver sends a page that waits for input

#### Scenario: Reconfiguration

- **GIVEN** a configured driver
- **WHEN** a Remote starts a setup marked as a reconfiguration
- **THEN** the driver sends the same page, with the address in effect in the address field

### Requirement: A second setup while one runs is rejected

While a setup waits for input or works, the driver SHALL answer the start of another setup, of
the same or of another Remote, with the result code 400 `BAD_REQUEST`. The running setup SHALL go
on.

#### Scenario: Two Remotes

- **GIVEN** a setup of one Remote waits for input
- **WHEN** another Remote starts a setup
- **THEN** the second request is answered with 400 `BAD_REQUEST`, and the first setup still accepts its input

### Requirement: A setup disconnects from Home Assistant

When a setup starts, the driver SHALL close its connection to Home Assistant and report the
device state `DISCONNECTED` to every connected Remote. Until the setup has ended, it SHALL NOT
connect to Home Assistant, also when a Remote asks it to connect.

#### Scenario: Setup of a connected driver

- **GIVEN** a driver that is connected to Home Assistant
- **WHEN** a Remote starts a setup
- **THEN** the connection to Home Assistant is closed and every Remote gets the device state `DISCONNECTED`

#### Scenario: Connect request during a setup

- **GIVEN** a setup waits for input
- **WHEN** a Remote asks the driver to connect
- **THEN** the driver does not connect to Home Assistant

### Requirement: The checkbox expert chooses the page of the setup

A setup SHALL have one page. When the setup is started with the value `true` for `expert`, the
page SHALL be the expert page; with any other value or without `expert`, it SHALL be the address
page.

#### Scenario: Normal setup

- **WHEN** a Remote starts a setup with `expert` `false`
- **THEN** the driver sends the address page

#### Scenario: Expert setup

- **WHEN** a Remote starts a setup with `expert` `true`
- **THEN** the driver sends the expert page, which has no field for the address or the token

### Requirement: The address page asks for the address and the token

The address page SHALL have the settings `info`, a label; `url`, a text field with the address
in effect, which is `ws://homeassistant.local:8123/api/websocket` when no source holds one; and
`token`, a password field without a value. The label of `token` SHALL say whether a token is
configured already, in which case the field can stay empty.

#### Scenario: First setup

- **GIVEN** a driver without a stored address or token
- **WHEN** the address page is sent
- **THEN** `url` holds `ws://homeassistant.local:8123/api/websocket`, `token` is empty, and its label says that no token is configured yet

#### Scenario: Configured driver

- **GIVEN** a driver with a stored address and token
- **WHEN** the address page is sent
- **THEN** `url` holds the stored address, `token` is empty, and its label says that an empty field keeps the old token

### Requirement: The address page has no fields when the Remote provides the connection data

When the Remote provides both the address and the token, as `driver-configuration` defines, the
address page SHALL have no field to fill in: only `info`, a label that says that the
configuration was provided, and `url`, a label that shows the provided address.

#### Scenario: Address and token from the Remote

- **GIVEN** the Remote provides an address and a token
- **WHEN** a setup is started without `expert`
- **THEN** the page shows the provided address as a label and has no text or password field

#### Scenario: Only a token from the Remote

- **GIVEN** the Remote provides a token and no address
- **WHEN** a setup is started without `expert`
- **THEN** the page has the fields `url` and `token`, and the label of `token` says that an empty field keeps the old token

### Requirement: The expert page offers the connection settings

The expert page SHALL have these settings, each with the value in effect: `connection_timeout`,
`request_timeout`, `disconnect_in_standby`, `max_frame_size_kb`, `reconnect.attempts`,
`reconnect.duration_ms`, `reconnect.duration_max_ms`, `reconnect.backoff_factor`,
`heartbeat_interval`, `heartbeat_timeout`, `ping_frames` and `disable_cert_validation`.

#### Scenario: Expert page of a configured driver

- **GIVEN** a driver with a stored request timeout of 10 seconds
- **WHEN** the expert page is sent
- **THEN** it has the twelve settings, and `request_timeout` holds 10

### Requirement: Fields of the expert page for timeouts, frame size and switches

`connection_timeout` and `request_timeout` SHALL be number fields in seconds that declare the
range 3 to 30, and `max_frame_size_kb` a number field that declares the range 1024 to 16384.
`disconnect_in_standby`, `ping_frames` and `disable_cert_validation` SHALL be checkboxes.

#### Scenario: Declared range of a timeout

- **WHEN** the expert page is sent
- **THEN** `connection_timeout` is a number field with the minimum 3 and the maximum 30

### Requirement: Fields of the expert page for reconnecting and the heartbeat

These SHALL be number fields that declare a range: `reconnect.attempts` 0 to 2000000,
`reconnect.duration_ms` 100 to 600000 and `reconnect.duration_max_ms` 1000 to 600000, both in
milliseconds, `reconnect.backoff_factor` 1 to 10 with one decimal, and `heartbeat_interval` 0 to
60 and `heartbeat_timeout` 0 to 300, both in seconds.

#### Scenario: Declared range of the backoff factor

- **WHEN** the expert page is sent
- **THEN** `reconnect.backoff_factor` is a number field with the minimum 1, the maximum 10 and one decimal

### Requirement: An entered address is completed to a WebSocket address

The driver SHALL remove white space around an entered address. An address without a scheme SHALL
get the scheme `ws`; the scheme `http` SHALL become `ws` and `https` `wss`, in any case of the
letters. The driver SHALL NOT add a port or a path: the rest of the address is used as entered.

#### Scenario: Host and port without a scheme

- **WHEN** the user enters `ha.example.com:8123/api/websocket`
- **THEN** the address is `ws://ha.example.com:8123/api/websocket`

#### Scenario: HTTPS address

- **WHEN** the user enters ` HTTPS://ha.example.com/api/websocket `
- **THEN** the address is `wss://ha.example.com/api/websocket`

#### Scenario: Host only

- **WHEN** the user enters `192.168.1.20`
- **THEN** the address is `ws://192.168.1.20/`, without the port or the path of the Home Assistant WebSocket API

### Requirement: An address that cannot be used is rejected

The driver SHALL answer the input with the result code 400 `BAD_REQUEST`, and store nothing,
when the entered address is empty, is not a URL also with the scheme `ws` put in front, or has
another scheme than `ws`, `wss`, `http` or `https`.

#### Scenario: Other scheme

- **WHEN** the user enters `ftp://ha.example.com`
- **THEN** the input is answered with 400 `BAD_REQUEST`, and the stored settings are unchanged

#### Scenario: Empty address

- **WHEN** the user clears the address field and continues
- **THEN** the input is answered with 400 `BAD_REQUEST`

### Requirement: The token is required once and can stay empty afterwards

An entered token SHALL replace the stored one. When the token field is empty and a token is in
effect, from the stored settings or from another source, the driver SHALL leave the stored token
as it is. When the token field is empty and no token is in effect, the driver SHALL answer the
input with the result code 400 `BAD_REQUEST`, and store nothing.

#### Scenario: First setup without a token

- **GIVEN** a driver without a token from any source
- **WHEN** the user enters an address and leaves the token empty
- **THEN** the input is answered with 400 `BAD_REQUEST`

#### Scenario: Change of the address only

- **GIVEN** a configured driver
- **WHEN** the user enters another address and leaves the token empty
- **THEN** the setup stores the new address and keeps the token

#### Scenario: New token

- **GIVEN** a configured driver
- **WHEN** the user enters another token
- **THEN** the setup stores the new token, and the next connection authenticates with it

### Requirement: The values of the expert page are taken with the setup

The driver SHALL take every value of the expert page that is within the range its field
declares, and SHALL leave a setting the input does not hold as it is. The values SHALL be stored
with the setup, as `driver-configuration` defines.

#### Scenario: Two timeouts

- **GIVEN** a request timeout of 6 seconds and a connection timeout of 6 seconds in effect
- **WHEN** the user enters a request timeout of 10 on the expert page
- **THEN** the setup ends successfully, the request timeout is 10, and the connection timeout is still 6

### Requirement: Only input values in answer to a page are accepted

The driver SHALL accept the answer to its page only as a set of input values, which may be
empty, and only while its page waits for it. Another kind of answer, and input when no page
waits, SHALL be answered with the result code 400 `BAD_REQUEST`.

#### Scenario: Input without a setup

- **GIVEN** no setup runs
- **WHEN** a Remote sends input values of a setup
- **THEN** the request is answered with 400 `BAD_REQUEST`

#### Scenario: Empty input for a page without fields

- **GIVEN** the address page without fields waits, because the Remote provides the connection data
- **WHEN** the Remote answers with an empty set of input values
- **THEN** the input is acknowledged and the setup ends successfully

### Requirement: A setup ends successfully once the settings are stored

After accepted input the driver SHALL store the settings as `driver-configuration` defines,
acknowledge the input, start to connect to Home Assistant with the new settings, and about 2
seconds later report the setup as stopped with the state `OK` to the Remote that ran it. From
then on the driver SHALL be configured.

#### Scenario: Setup with an address and a token

- **GIVEN** a driver that needs a setup
- **WHEN** the user enters an address and a token on the address page
- **THEN** the input is acknowledged, the driver connects to that address, and about 2 seconds later the Remote gets the end of the setup with the state `OK`

#### Scenario: Requests after a setup

- **GIVEN** a setup has ended with the state `OK`
- **WHEN** the Remote asks for the available entities
- **THEN** the request is not answered with "setup required"

### Requirement: A setup has a time limit

A setup SHALL be limited to 300 seconds from its accepted start, or to the number of seconds in
the environment variable `UC_SETUP_TIMEOUT`; the value 0 SHALL mean no limit, and a value that
is not a whole number the default. When the limit is reached, the driver SHALL report the setup
as stopped with the state `ERROR` and the error `TIMEOUT` to the Remote that ran it.

#### Scenario: No input within the limit

- **GIVEN** `UC_SETUP_TIMEOUT` is not set
- **WHEN** a setup waits 300 seconds for input
- **THEN** the Remote gets the end of the setup with the state `ERROR` and the error `TIMEOUT`

#### Scenario: No limit

- **GIVEN** `UC_SETUP_TIMEOUT` is `0`
- **WHEN** a setup waits longer than 300 seconds for input
- **THEN** the setup still accepts the input

### Requirement: An aborted first setup leaves the driver in need of a setup

When a Remote aborts the first setup of a driver, one that has no token yet, the driver SHALL
end the setup without a message to the Remote, store nothing, stay disconnected from Home
Assistant, and need a setup.

#### Scenario: Abort on the address page

- **GIVEN** a first setup waits for input on the address page
- **WHEN** the Remote aborts the setup
- **THEN** nothing is stored, the driver needs a setup, and a new setup can be started

### Requirement: An aborted reconfiguration continues with the settings in effect

When a Remote aborts a setup that was marked as a reconfiguration, and the driver has an address
and a token, the driver SHALL be configured as before and connect to Home Assistant again with
the settings in effect.

#### Scenario: Abort of a reconfiguration

- **GIVEN** a configured driver whose reconfiguration waits for input
- **WHEN** the Remote aborts the setup
- **THEN** the driver connects to Home Assistant with the settings it had, and answers requests for entities again

### Requirement: A driver that needs a setup refuses other requests

While the driver needs a setup, it SHALL answer a request for the available entities or the entity states at once with the
code 503, as `entity-catalog` defines, and an entity command as one for an entity it does not have. It SHALL answer the
requests for the driver version, the driver metadata and the device state, and the requests of the setup, as at any other
time. While a setup of a configured driver runs, requests about entities SHALL be answered as at any other time.

#### Scenario: Entities before a setup

- **GIVEN** a driver that needs a setup
- **WHEN** a Remote asks for the available entities
- **THEN** the request is answered at once with the code 503 and the reason `DEVICE_UNAUTHORIZED`

#### Scenario: Metadata before a setup

- **GIVEN** a driver that needs a setup
- **WHEN** a Remote asks for the metadata of the driver
- **THEN** the driver answers with its metadata, including the introduction page

### Requirement: A driver that needs a setup connects once it has connection data

When a Remote connects to a driver that needs a setup, wakes up, or asks it to connect again, and an address and a token are
available by then, as `driver-configuration` defines, the driver SHALL connect, and SHALL answer the requests of a Remote as a
configured driver, without a setup. Without an address or a token it SHALL NOT connect.

#### Scenario: The Remote provides the connection data later

- **GIVEN** a driver that needs a setup, and a Remote that provides an address and a token afterwards
- **WHEN** the Remote asks the driver to connect again
- **THEN** the driver connects to that address with that token

#### Scenario: Connect request without a token

- **GIVEN** a driver that needs a setup and has no token from any source
- **WHEN** a Remote asks the driver to connect
- **THEN** the driver does not connect to Home Assistant
