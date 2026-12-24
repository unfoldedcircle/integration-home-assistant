# driver-setup Specification Delta

## ADDED Requirements

### Requirement: The address and the token are checked before they are stored

After the last page the driver SHALL connect to Home Assistant with the address, the token and the connection settings of the setup, for at most 15 seconds. Only when Home Assistant accepts the token, or when the user saves them without a connection, the settings SHALL be stored. The check SHALL do nothing but log in: the Unfolded Circle component of Home Assistant does not hear of it.

#### Scenario: Wrong token

- **GIVEN** a configured driver
- **WHEN** the user enters a token that Home Assistant rejects
- **THEN** the address page is shown again and says that the token is not accepted, and the stored settings are unchanged

#### Scenario: Server that does not answer

- **WHEN** the user enters the address of a host that does not answer
- **THEN** the address page is shown again after at most 15 seconds and says that there is no answer

#### Scenario: Certificate that is not trusted

- **GIVEN** a Home Assistant server with its own certificate, and a setup with `expert` `true`
- **WHEN** the user enters its address and token, and ticks `disable_cert_validation`
- **THEN** the setup ends successfully

### Requirement: Settings can be saved without a connection

The address page that is shown again because the check failed SHALL have the checkbox `save_anyway`, not ticked. When the user ticks it, the driver SHALL store the settings entered in this setup without another check or
another page, and end the setup with the state `OK`. An address that cannot be used and a missing token SHALL be errors all the same.

#### Scenario: Setup while Home Assistant is off

- **GIVEN** a configured driver, and Home Assistant is not running
- **WHEN** the user changes the address in a setup, the check fails, and the user ticks `save_anyway`
- **THEN** the setup ends with the state `OK`, and the driver connects to the new address when Home Assistant is started

#### Scenario: Expert setting while Home Assistant is off

- **GIVEN** a setup with `expert` `true` in which the user has entered a request timeout of 10 seconds, and the check has failed
- **WHEN** the user ticks `save_anyway`
- **THEN** the setup ends without the expert page again, and the request timeout is 10

#### Scenario: First page

- **WHEN** a Remote starts a setup
- **THEN** the address page has no `save_anyway`

### Requirement: A page is shown again with the reason

When the input of a page cannot be used, the check fails, or the settings cannot be stored, the driver SHALL show a page again with the reason: for a value of the expert page that page, otherwise the address page. The
page SHALL have the values the user entered, except a token. No reason SHALL contain a token.

#### Scenario: Token entered before

- **GIVEN** the address page is shown again because the server did not answer
- **WHEN** the user corrects the address and leaves the token empty
- **THEN** the driver uses the token the user entered the first time

#### Scenario: Rejected token

- **GIVEN** a configured driver, and the address page is shown again because Home Assistant rejected the entered token
- **WHEN** the user leaves the token empty
- **THEN** the driver uses the token it had before the setup

### Requirement: The connection stays during a setup

A setup SHALL NOT change the connection to Home Assistant, the device state or the entities before its settings are stored. The stored settings SHALL then replace those of the connection at once, without a restart.

#### Scenario: Setup of a connected driver

- **GIVEN** a driver that is connected to Home Assistant
- **WHEN** a Remote starts a setup and sends a command to an entity
- **THEN** the command is carried out

#### Scenario: New address

- **GIVEN** a driver that is connected to one server
- **WHEN** a setup is completed with the address of another one
- **THEN** the driver closes the connection to the first server and connects to the second one

### Requirement: The checkbox expert adds the expert page

A setup SHALL begin with the address page. When it is started with the value `true` for `expert`, the expert page SHALL follow it; with any other value or without `expert`, there SHALL be no other page.

#### Scenario: Normal setup

- **WHEN** a Remote starts a setup with `expert` `false`, and the user completes the address page
- **THEN** the driver checks the connection

#### Scenario: Expert setup

- **WHEN** a Remote starts a setup with `expert` `true`, and the user completes the address page
- **THEN** the driver shows the expert page, which has no field for the address or the token

### Requirement: A setup that does not end successfully changes nothing

When a setup is aborted, reaches its time limit, or its Remote disconnects before its settings are stored, the driver SHALL store nothing and SHALL go on with the settings in effect. A driver with an address and a token SHALL NOT need a setup then. A new
setup SHALL have the whole time limit.

#### Scenario: Reconfiguration that reaches the time limit

- **GIVEN** a configured driver whose reconfiguration waits for input
- **WHEN** the time limit is reached
- **THEN** the Remote gets the error `TIMEOUT`, and requests for entities are answered as before

#### Scenario: Remote that disconnects

- **GIVEN** a setup waits for input
- **WHEN** the connection of its Remote is lost
- **THEN** another Remote can start a setup

## MODIFIED Requirements

### Requirement: The texts of the setup are sent in the languages the driver has

The driver SHALL have every title, label, text and error of the setup in `da_DK`, `de_CH`, `de_DE`, `en_US`, `es_ES`, `fi_FI`, `fr_FR`, `hu_HU`, `it_IT`, `nl_NL`, `no_NO`, `pl_PL`, `pt_PT`, `sk_SK` and `sv_SE`. It SHALL send
the setup pages and errors only in English and in the language the Remote names with the setup, or else in the configured language of the Remote, and in all languages when neither is known. The introduction page SHALL have all languages.

#### Scenario: Remote set to German

- **WHEN** a Remote starts a setup with the language `de_CH`
- **THEN** the texts of the address page are sent in `de_CH` and in English only

#### Scenario: Text without a translation

- **WHEN** a Remote set to a language the driver has no texts in shows a page
- **THEN** every text of the page is available in English

#### Scenario: Language not known

- **WHEN** a Remote that has not told its language starts a setup
- **THEN** every text of the page is sent in all languages the driver has

### Requirement: A second setup while one runs is rejected

While a setup runs, the driver SHALL answer the start of another setup of another Remote with the result code 503 `SERVICE_UNAVAILABLE`, and the running setup SHALL go on. When the Remote of the running setup starts another one, the
new one SHALL replace it.

#### Scenario: Two Remotes

- **GIVEN** a setup of one Remote waits for input
- **WHEN** another Remote starts a setup
- **THEN** the second request is answered with 503 `SERVICE_UNAVAILABLE`, and the first setup still accepts its input

#### Scenario: The same Remote starts again

- **GIVEN** a setup of a Remote waits for input
- **WHEN** the same Remote starts a setup
- **THEN** the driver sends the address page of the new setup

### Requirement: The expert page offers the connection settings

The expert page SHALL have these settings, each with the value in effect, or the lowest one of its range if that is higher: `connection_timeout`, `request_timeout`, `max_frame_size_kb`, `reconnect.duration_ms`, `reconnect.duration_max_ms`, `reconnect.backoff_factor`,
`heartbeat_interval`, `heartbeat_timeout`, `ping_frames` and `disable_cert_validation`.

#### Scenario: Expert page of a configured driver

- **GIVEN** a driver with a stored request timeout of 10 seconds
- **WHEN** the expert page is sent
- **THEN** it has the ten settings, and `request_timeout` holds 10

### Requirement: Fields of the expert page for timeouts, frame size and switches

`connection_timeout` and `request_timeout` SHALL be number fields in seconds that declare the
range 3 to 30, and `max_frame_size_kb` a number field that declares the range 1024 to 16384.
`ping_frames` and `disable_cert_validation` SHALL be checkboxes.

#### Scenario: Declared range of a timeout

- **WHEN** the expert page is sent
- **THEN** `connection_timeout` is a number field with the minimum 3 and the maximum 30

### Requirement: Fields of the expert page for reconnecting and the heartbeat

These SHALL be number fields that declare a range: `reconnect.duration_ms` 100 to 600000 and `reconnect.duration_max_ms` 1000 to 600000, both in
milliseconds, `reconnect.backoff_factor` 1 to 10 with one decimal, and `heartbeat_interval` 0 to
60 and `heartbeat_timeout` 6 to 300, both in seconds. The label of `heartbeat_interval` SHALL say that 0 turns the heartbeat off.

#### Scenario: Declared range of the backoff factor

- **WHEN** the expert page is sent
- **THEN** `reconnect.backoff_factor` is a number field with the minimum 1, the maximum 10 and one decimal

### Requirement: An address that cannot be used is rejected

The driver SHALL show the address page again with the reason, and store nothing,
when the entered address is empty, is not a URL also with the scheme `ws` put in front, or has
another scheme than `ws`, `wss`, `http` or `https`.

#### Scenario: Other scheme

- **WHEN** the user enters `ftp://ha.example.com`
- **THEN** the page is shown again with the reason, and the stored settings are unchanged

#### Scenario: Empty address

- **WHEN** the user clears the address field and continues
- **THEN** the page is shown again and asks for an address

### Requirement: The token is required once and can stay empty afterwards

An entered token SHALL replace the stored one. When the token field is empty and a token is in
effect, from the stored settings or from another source, the driver SHALL leave the stored token
as it is. When the token field is empty, also after white space is removed, and no token is in effect, the driver SHALL show the address
page again and ask for a token.

#### Scenario: First setup without a token

- **GIVEN** a driver without a token from any source
- **WHEN** the user enters an address and leaves the token empty
- **THEN** the page is shown again and asks for a token

#### Scenario: Change of the address only

- **GIVEN** a configured driver
- **WHEN** the user enters another address and leaves the token empty
- **THEN** the setup stores the new address and keeps the token

#### Scenario: New token

- **GIVEN** a configured driver
- **WHEN** the user enters another token
- **THEN** the setup stores the new token, and the next connection authenticates with it

### Requirement: The values of the expert page are taken with the setup

The driver SHALL take the values of the expert page when each is within the range its field declares, the heartbeat interval is 0 or at least 5, the heartbeat timeout is longer than the interval, and the longest reconnect delay is not shorter than the first. Otherwise
it SHALL show the page again and name the setting. Stored values that break these rules SHALL NOT prevent a setup without the expert page. It SHALL leave a setting the input does not hold as it is.

#### Scenario: Two timeouts

- **GIVEN** a request timeout of 6 seconds and a connection timeout of 6 seconds in effect
- **WHEN** the user enters a request timeout of 10 on the expert page
- **THEN** the setup ends successfully, the request timeout is 10, and the connection timeout is still 6

#### Scenario: Value out of range

- **WHEN** the user enters a request timeout of 60 seconds
- **THEN** the expert page is shown again and names the setting and its range

#### Scenario: Heartbeat off

- **WHEN** the user enters a heartbeat interval of 0 on the expert page
- **THEN** the setup ends successfully, and the driver sends no heartbeat on its connections, also after a restart

### Requirement: Only input values in answer to a page are accepted

The driver SHALL accept the answer to its page only as a set of input values, which may be
empty, and only while its page waits for it. Another kind of answer, and input when no page
waits, SHALL be answered with the result code 400 `BAD_REQUEST`.

#### Scenario: Input without a setup

- **GIVEN** no setup runs
- **WHEN** a Remote sends input values of a setup
- **THEN** the request is answered with 400 `BAD_REQUEST`

#### Scenario: Empty input for a page without fields

- **GIVEN** the address page without fields waits, because the Remote provides the connection data, and Home Assistant accepts them
- **WHEN** the Remote answers with an empty set of input values
- **THEN** the input is acknowledged and the setup ends successfully

### Requirement: A setup ends successfully once the settings are stored

After the check, or without one when the user saves without a connection, the driver SHALL store the settings as `driver-configuration` defines, connect to Home Assistant with them, and report the setup as stopped with the state `OK` to the Remote that ran it as soon as
this connection can be used, at the latest after 10 seconds, or at once without a check. From then on the driver SHALL be configured.

#### Scenario: Setup with an address and a token

- **GIVEN** a driver that needs a setup
- **WHEN** the user enters an address and a token that Home Assistant accepts
- **THEN** the driver connects to that address, and the Remote gets the end of the setup with the state `OK`

#### Scenario: Requests after a setup

- **GIVEN** a setup has ended with the state `OK`
- **WHEN** the Remote asks for the available entities
- **THEN** it gets the entities of Home Assistant

### Requirement: A setup has a time limit

A setup SHALL be limited to 300 seconds from its accepted start, or to the number of seconds in
the environment variable `UC_SETUP_TIMEOUT`; the value 0 SHALL mean no limit. For a value that is not a whole number
the driver SHALL log an error and use 300 seconds. When the limit is reached, the driver SHALL report the setup
as stopped with the state `ERROR` and the error `TIMEOUT` to the Remote that ran it.

#### Scenario: No input within the limit

- **GIVEN** `UC_SETUP_TIMEOUT` is not set
- **WHEN** a setup waits 300 seconds for input
- **THEN** the Remote gets the end of the setup with the state `ERROR` and the error `TIMEOUT`

#### Scenario: No limit

- **GIVEN** `UC_SETUP_TIMEOUT` is `0`
- **WHEN** a setup waits longer than 300 seconds for input
- **THEN** the setup still accepts the input

#### Scenario: Invalid limit

- **GIVEN** `UC_SETUP_TIMEOUT` is `5m`
- **WHEN** the driver starts
- **THEN** it runs, the log has an error that names the variable, and a setup is limited to 300 seconds

## REMOVED Requirements

### Requirement: A setup disconnects from Home Assistant

**Reason**: The connection is only replaced when new settings are stored (SF-3).
**Migration**: "The connection stays during a setup".

### Requirement: The checkbox expert chooses the page of the setup

**Reason**: An expert setup has both pages (D-DS-3).
**Migration**: "The checkbox expert adds the expert page".

### Requirement: An aborted reconfiguration continues with the settings in effect

**Reason**: It holds for every setup of a configured driver, whatever ends it (D-DS-8 to D-DS-10).
**Migration**: "A setup that does not end successfully changes nothing".
