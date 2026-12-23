# driver-configuration Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
