# driver-configuration Specification

## Purpose

The driver needs the address of a Home Assistant server, an access token and some connection
settings. This capability defines where these settings come from, how the settings of a setup are
stored, which stored formats a later version must still read, and what identifies the driver to a
Remote. It is what an existing installation relies on when the driver is updated. The setup
itself is defined by `driver-setup`, the use of the settings by `connection-lifecycle`.

## Requirements

### Requirement: An update keeps the configuration

After an update of the driver, an installation SHALL work as before without a new setup: the
driver SHALL read the settings an earlier version stored, and the connection data the Remote
provides, and connect to the same Home Assistant server with them.

#### Scenario: Update of a configured driver

- **GIVEN** a driver that was set up with an address and an access token by an earlier version
- **WHEN** the driver is updated and started
- **THEN** it connects to that Home Assistant server with that token, and no setup is asked for

### Requirement: The settings of a setup are stored in one file

The driver SHALL keep the Home Assistant settings of a setup in one JSON file in its
configuration directory. The configuration directory SHALL be the one the environment variable
`UC_CONFIG_HOME` names, and the working directory without it. The file SHALL be named
`home-assistant.json`, or as the environment variable `UC_USER_CFG_FILENAME` says.

#### Scenario: Default file name

- **GIVEN** `UC_CONFIG_HOME` names a directory and `UC_USER_CFG_FILENAME` is not set
- **WHEN** a setup is completed
- **THEN** the settings are in the file `home-assistant.json` in that directory

#### Scenario: Another file name

- **GIVEN** `UC_USER_CFG_FILENAME` is `ha.json`
- **WHEN** a setup is completed
- **THEN** the settings are in the file `ha.json` in the configuration directory

### Requirement: The stored file holds one object with the Home Assistant settings

The stored file SHALL be a JSON object with the member `hass`, an object that holds the settings,
whatever the name of the file ends with. Its members are defined by the following requirements. A member the
driver does not know SHALL be ignored when the file is read, inside of `hass` and next to it.

#### Scenario: Stored file

- **WHEN** a setup is completed with the address `ws://ha.example.com:8123/api/websocket`
- **THEN** the stored file is a JSON object whose member `hass` has the member `url` with that address

#### Scenario: Unknown member

- **GIVEN** a stored file whose `hass` object has a member the driver does not know
- **WHEN** the driver starts
- **THEN** the driver uses the settings of the file and ignores that member

#### Scenario: Settings of the server in the stored file

- **GIVEN** a stored file with a member `integration` next to `hass`
- **WHEN** the driver starts
- **THEN** that member has no effect

### Requirement: Stored address and access token

`hass.url` SHALL be the WebSocket address of the Home Assistant server as a string, and
`hass.token` the access token as a string, without white space around it. An empty token SHALL
mean that there is none.

#### Scenario: Token with white space

- **WHEN** a setup is completed with a token that ends with a line break
- **THEN** `hass.token` holds the token without the line break

### Requirement: Stored connection settings

The `hass` object SHALL hold `connection_timeout` and `request_timeout` as whole seconds,
`max_frame_size_kb` as a whole number of kilobytes, and `disconnect_in_standby` and
`disable_cert_validation` as booleans.

#### Scenario: Timeouts

- **WHEN** a setup is completed with a connection timeout of 10 seconds
- **THEN** `hass.connection_timeout` is the number 10

### Requirement: Stored reconnect settings

`hass.reconnect` SHALL be an object with `attempts` as a whole number, `duration_ms` and
`duration_max_ms` as whole milliseconds, and `backoff_factor` as a number.

#### Scenario: Reconnect settings of a setup

- **WHEN** a setup is completed with at most 5 reconnect attempts
- **THEN** `hass.reconnect.attempts` is the number 5

### Requirement: Stored heartbeat settings

`hass.heartbeat` SHALL be an object with `interval_sec` and `timeout_sec` as whole seconds and
`ping_frames` as a boolean.

#### Scenario: Heartbeat settings of a setup

- **WHEN** a setup is completed with a heartbeat interval of 30 seconds and a timeout of 60 seconds
- **THEN** `hass.heartbeat.interval_sec` is 30 and `hass.heartbeat.timeout_sec` is 60

### Requirement: A file of an earlier version is read

The driver SHALL read a stored file of every released version. A setting the file does not hold
SHALL have its default: `request_timeout` 6, `disconnect_in_standby` true,
`disable_cert_validation` false and `heartbeat.ping_frames` false for the settings added since
the first version with a setup, and the default of `connection-lifecycle` for every other one.

#### Scenario: File of the first version with a setup

- **GIVEN** a stored file with `url`, `token`, `connection_timeout`, `max_frame_size_kb`, `reconnect` and a `heartbeat` without `ping_frames`
- **WHEN** the driver starts
- **THEN** it uses these values, a request timeout of 6 seconds, disconnects in standby, validates certificates and does not use ping frames

### Requirement: A stored value is used as it is stored

The driver SHALL use the value of a stored setting also when the default of that setting has
changed since it was stored, except for the reconnect attempts of the next requirement. Only a
setup SHALL change a stored value.

#### Scenario: Default that changed later

- **GIVEN** a file stored by a version whose default maximum frame size was 5120 kilobytes, with `max_frame_size_kb` 5120
- **WHEN** a version with another default starts
- **THEN** it uses a maximum frame size of 5120 kilobytes

### Requirement: 100 reconnect attempts are read as no limit

A number of 100 reconnect attempts SHALL be read as 0, which means no limit. It was the default
of the versions 0.2.0 to 0.5.0, whose setup stored it with the other settings, so that such an
installation would give up after 100 failed attempts although nobody chose that limit. The driver
SHALL leave the stored file as it is; the next setup stores the value in effect.

#### Scenario: File of an early version

- **GIVEN** a file stored by version 0.4.0, with `reconnect.attempts` 100
- **WHEN** the driver starts and Home Assistant cannot be reached
- **THEN** the driver keeps trying to reconnect after 100 failed attempts, and the stored file is unchanged

#### Scenario: Another limit

- **GIVEN** a stored file with `reconnect.attempts` 50
- **WHEN** the driver starts and Home Assistant cannot be reached
- **THEN** the driver gives up after 50 failed reconnect attempts

### Requirement: Reconnect and heartbeat settings out of range are replaced by the defaults

Reconnect settings with a `backoff_factor` below 1, a `duration_ms` below 100 or a
`duration_max_ms` below 1000 SHALL be replaced as a whole by the default reconnect settings.
Heartbeat settings with an interval or a timeout below 5 seconds, or a timeout that is not
longer than the interval, SHALL be replaced as a whole by the default heartbeat settings. The
other settings SHALL be used as given.

#### Scenario: Timeout not longer than the interval

- **GIVEN** stored settings with a heartbeat interval of 30 seconds and a timeout of 30 seconds
- **WHEN** the driver starts
- **THEN** it uses the default heartbeat interval and timeout, and the stored address and token

#### Scenario: Reconnect delay too short

- **GIVEN** stored settings with `reconnect.duration_ms` 50 and `reconnect.attempts` 3
- **WHEN** the driver starts
- **THEN** it uses the default reconnect settings, including the default number of attempts

### Requirement: An address with an HTTP scheme is a WebSocket address

An address with the scheme `http` SHALL be used with the scheme `ws`, and one with `https` with
`wss`, whatever source it comes from.

#### Scenario: Stored HTTPS address

- **GIVEN** a stored address `https://ha.example.com/api/websocket`
- **WHEN** the driver connects
- **THEN** it connects to `wss://ha.example.com/api/websocket`

### Requirement: A stored file that cannot be used does not stop the driver

When the stored file is not valid JSON, holds a value of the wrong type, or holds an address
with another scheme than `ws`, `wss`, `http` or `https`, the driver SHALL start as if there were
no stored file, and SHALL leave the file as it is.

#### Scenario: Damaged file

- **GIVEN** a stored file that ends in the middle of a value, and no other source of a token
- **WHEN** the driver starts
- **THEN** the driver runs, needs a setup, and the file is unchanged

### Requirement: The driver needs a setup without an address or a token

The driver SHALL be configured when it has an address with a host name and a token that is not
empty, from any source. Otherwise it SHALL need a setup, as `driver-setup` defines.

#### Scenario: Nothing stored

- **GIVEN** no stored file, no environment variable with a token and no connection data of the Remote
- **WHEN** the driver starts
- **THEN** it needs a setup

#### Scenario: Token from the environment

- **GIVEN** no stored file, and the environment variables `UC_HASS_URL` and `UC_HASS_TOKEN` with an address and a token
- **WHEN** the driver starts
- **THEN** it is configured and connects to that address without a setup

### Requirement: A setup stores all settings before it ends

When the user has entered the settings of a setup, the driver SHALL store all Home Assistant
settings in effect, also those the setup did not ask for, before it reports the setup as
finished. The next connection SHALL use them, without a restart of the driver.

#### Scenario: New address

- **GIVEN** a configured driver
- **WHEN** a setup is completed with another address
- **THEN** the stored file holds the new address and every other setting, and the driver connects to the new address

### Requirement: A setup whose settings cannot be stored fails

When the stored file cannot be written, the driver SHALL answer the settings of the setup with
an error, and SHALL keep using the settings it had before.

#### Scenario: Configuration directory not writable

- **GIVEN** a configured driver whose configuration directory cannot be written
- **WHEN** the user enters another address in a setup
- **THEN** the entered settings are answered with an error, and the driver keeps connecting to the address it had

### Requirement: Settings come from several sources in a fixed order

A Home Assistant setting SHALL have the value of the last of these sources that holds it: the
default; the stored file; the environment, where `UC_HASS_URL` is the address and
`UC_HASS_TOKEN` the token. The environment is defined by `driver-runtime`. An empty `UC_HASS_TOKEN` counts
as a value: the driver SHALL then not use a stored token, and SHALL log an error that names the variable.

#### Scenario: Environment and stored file

- **GIVEN** a stored file with one address, and `UC_HASS_URL` with another
- **WHEN** the driver starts
- **THEN** it connects to the address of `UC_HASS_URL`

#### Scenario: Setting that only the default holds

- **GIVEN** a stored file without `max_frame_size_kb`, and no other source that holds it
- **WHEN** the driver starts
- **THEN** it uses the default maximum frame size

#### Scenario: Empty token in the environment

- **GIVEN** a stored file with an address and a token, no connection data of the Remote, and an empty `UC_HASS_TOKEN`
- **WHEN** the driver starts
- **THEN** it runs and needs a setup, and the log has an error that names `UC_HASS_TOKEN`

### Requirement: Connection data provided by the Remote comes first

When the environment variable `UC_TOKENS_HOME` names a directory, the content of its file
`ws-ha-api` SHALL be the token and the content of its file `ws-ha-api-URL` the address, each
without white space around it and before every other source. Each file SHALL count on its own. A
file that is missing or cannot be read, and an address that is not a URL, SHALL leave the value
of the other sources in effect.

#### Scenario: Both files

- **GIVEN** a stored file with an address and a token, and both files with another address and another token
- **WHEN** the driver connects
- **THEN** it connects to the address and with the token of the two files

#### Scenario: Only the token file

- **GIVEN** a stored address, and the file `ws-ha-api` with a token
- **WHEN** the driver connects
- **THEN** it connects to the stored address with the token of the file

#### Scenario: No directory

- **GIVEN** `UC_TOKENS_HOME` is not set
- **WHEN** the driver connects
- **THEN** it uses the address and the token of the other sources

### Requirement: Connection data of the Remote is read for each connection and never stored

The driver SHALL read the two files each time it starts a connection, so that new connection
data is used by the next connection that is started, without a restart of the driver. It SHALL
NOT write their content into the stored file. When a connection is started is defined by
`connection-lifecycle`.

#### Scenario: The Remote provides a new token

- **GIVEN** a driver that is connected with the token of the file `ws-ha-api`
- **WHEN** the content of the file changes, and the driver is asked to disconnect and to connect again
- **THEN** it authenticates with the new token

#### Scenario: Setup while the Remote provides the connection data

- **GIVEN** both files exist
- **WHEN** a setup is completed
- **THEN** the stored file does not hold the address or the token of the two files

#### Scenario: Setup while the Remote provides only a token

- **GIVEN** a stored address and token, and only the file `ws-ha-api`
- **WHEN** a setup is completed without entering a token
- **THEN** the stored file holds the token it held before, not the one of the file

### Requirement: The driver declares that it takes connection data from the Remote

The metadata file of the driver, `driver.json`, SHALL list the feature `auth.external_tokens` as
not required, so that a Remote on which the driver is installed knows that it can provide the
address and the token of a Home Assistant server. The answer to a request for the driver metadata
does not hold the features, as `driver-runtime` defines.

#### Scenario: Metadata file

- **WHEN** the metadata file of a release is read
- **THEN** its features include `auth.external_tokens`, marked as not required

### Requirement: The driver identifier is hass

The driver SHALL identify itself to a Remote with the driver identifier `hass`. The configuration
of a Remote refers to the driver by it, and the connection data a Remote is given for the driver
is filed under it, so it SHALL NOT change with an update.

#### Scenario: Metadata after an update

- **WHEN** a Remote asks for the metadata of an updated driver
- **THEN** the driver identifier in the answer is `hass`

### Requirement: The stored file is replaced as a whole

When the driver stores settings, the stored file SHALL at every moment hold either the complete settings
from before or the complete new ones, also after a crash or a power loss. Only the user the driver runs as SHALL
be able to read the file.

#### Scenario: Power loss while a setup is stored

- **GIVEN** a configured driver
- **WHEN** the power fails while the settings of another setup are stored
- **THEN** the driver starts with the settings from before that setup or with the new ones, and needs no setup

#### Scenario: Access of other users

- **WHEN** a setup is completed on Linux
- **THEN** the stored file has the mode 0600

### Requirement: The released driver can read the stored file

The driver SHALL store every member that the released driver 0.20 stores, with the same names, types and
units, also a member that has no effect any more. `reconnect.attempts` and `disconnect_in_standby` SHALL
keep the value in effect when nothing else changes them.

#### Scenario: Back to the released driver

- **GIVEN** a setup was completed with the driver on the SDK
- **WHEN** the released driver 0.20 is installed in its place and starts
- **THEN** it uses the settings of that setup, and needs no setup

#### Scenario: Setting without effect

- **GIVEN** a stored file with `disconnect_in_standby` false
- **WHEN** a setup with another address is completed
- **THEN** the stored file holds the new address, and `disconnect_in_standby` false

### Requirement: Numbers and switches of the stored file may be written as text

A number of the stored file SHALL also be read when it is written as a string that holds it, and a
switch when it is written as one of the strings `true`, `on`, `yes`, `1`, `false`, `off`, `no` and `0`, in any
case of the letters, or as a number, where only 0 means off. The driver itself SHALL NOT write them this way.

#### Scenario: File written by hand

- **GIVEN** a stored file with `"connection_timeout": "10"` and `"disable_cert_validation": "yes"`
- **WHEN** the driver starts
- **THEN** it uses a connection timeout of 10 seconds and does not validate certificates
