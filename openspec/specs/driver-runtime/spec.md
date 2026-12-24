# driver-runtime Specification

## Purpose

The driver is one program that serves Remotes over WebSocket. This capability defines how it is
started, which settings and environment variables it takes, what it answers for its version and
its metadata, what is specific to its WebSocket endpoint, how it advertises itself on the
network, and what it logs. The Home Assistant side is defined by `home-assistant-connection` and
`connection-lifecycle`, the stored Home Assistant settings by `driver-configuration`, the setup
by `driver-setup`, and how the driver is built and released by `packaging-release`.

## Requirements

### Requirement: The command line shows the help and the version

Started with `--version` or `-V`, the driver SHALL print its name `uc-intg-hass` and its version
and end. Started with `--help` or `-h`, it SHALL print its options and end. In both cases it SHALL
NOT listen for Remotes.

#### Scenario: Version

- **WHEN** the driver is started with `--version`
- **THEN** it prints `uc-intg-hass` and its version, and ends without listening

### Requirement: The driver gives one version everywhere

The driver SHALL give one version, the version of its build as `packaging-release` defines it,
on the command line, in its version answer, in its metadata and in its advertisement.

#### Scenario: Release build

- **WHEN** the driver is built from the revision of the tag `v0.20.0`
- **THEN** its version is `0.20.0`

#### Scenario: Build after a release

- **WHEN** the driver is built from a revision five commits after the tag `v0.20.0`
- **THEN** its version starts with `0.20.0-5-g`, followed by the short commit identifier

### Requirement: The version answer names the driver, its version and the API model

The driver SHALL answer `get_driver_version` with the response `driver_version`: `name`, the
English name of the driver, `version.driver`, the version of the driver, and `version.api`, the
version of the Integration API model the driver was built with. It SHALL answer it also while it
needs a setup.

#### Scenario: Version request

- **WHEN** a Remote sends `get_driver_version` to a driver of version 0.20.0
- **THEN** the answer holds the name `Home Assistant`, `version.driver` `0.20.0` and a value for `version.api`

### Requirement: The metadata answer holds the driver metadata with the version of the driver

The driver SHALL answer `get_driver_metadata` with the response `driver_metadata`: the driver
identifier, the name, a description, the developer with name, e-mail address and address of the
support page, the home page, the icon, the release date, the minimum core API version, the setup
data schema, and `version` with the version of the driver. It SHALL NOT hold a token. The
identifier is defined by `driver-configuration`, the schema by `driver-setup`.

#### Scenario: Metadata request

- **WHEN** a Remote sends `get_driver_metadata` to a driver of version 0.20.0
- **THEN** the answer holds the version `0.20.0`, the name `Home Assistant` for the language `en`, and no member `token`

### Requirement: Remotes connect to the path /ws on port 8000

Without other settings the driver SHALL listen on all IPv4 addresses of its host, on port 8000,
for plain WebSocket connections, and SHALL accept a WebSocket connection on the path `/ws` only.
It SHALL serve several Remotes at the same time.

#### Scenario: Remote connects

- **WHEN** a Remote opens a WebSocket connection to `ws://<host>:8000/ws`
- **THEN** the connection is accepted

#### Scenario: Another path

- **WHEN** a client asks for a WebSocket connection on the path `/`
- **THEN** no WebSocket connection is made

### Requirement: Address and ports follow the environment

The driver SHALL listen on the address in `UC_INTEGRATION_INTERFACE` and the port in
`UC_INTEGRATION_HTTP_PORT`. `UC_INTEGRATION_HTTP_ENABLED` SHALL switch the plain listener, on by
default, and `UC_INTEGRATION_HTTPS_ENABLED` the secure one, off by default, with its port in
`UC_INTEGRATION_HTTPS_PORT`, 9443 by default. At least one of the two listeners SHALL be on.

#### Scenario: Local interface only

- **WHEN** the driver is started with `UC_INTEGRATION_INTERFACE=127.0.0.1` and `UC_INTEGRATION_HTTP_PORT=8100`
- **THEN** it accepts Remotes on `127.0.0.1` port 8100 only

#### Scenario: Secure listener switched off explicitly

- **WHEN** the driver is started with `UC_INTEGRATION_HTTPS_ENABLED=false`
- **THEN** it serves plain WebSocket only

### Requirement: The secure listener serves the same endpoint with a certificate from two files

With the secure listener on, the driver SHALL accept secure WebSocket connections on its port and
serve them as plain ones, with the certificate chain from the PEM file in
`UC_INTEGRATION_CERTS_PUBLIC` and the private key from the PEM file in
`UC_INTEGRATION_CERTS_PRIVATE`. The plain listener SHALL keep serving next to it unless it is
switched off.

#### Scenario: Both listeners

- **GIVEN** the secure listener is on, with a certificate and its key in the two files
- **WHEN** the driver is started
- **THEN** it accepts plain connections on port 8000 and secure connections on port 9443

### Requirement: The driver takes its other environment variables as their capabilities define

The driver SHALL take `UC_CONFIG_HOME`, `UC_USER_CFG_FILENAME` and `UC_TOKENS_HOME` as
`driver-configuration` defines, `UC_SETUP_TIMEOUT` as `driver-setup` defines, and
`UC_DISABLE_CERT_VERIFICATION` and `UC_HASS_MSG_TRACING` as `home-assistant-connection` defines.
`UC_DISABLE_MDNS_PUBLISH`, `UC_API_MSG_TRACING` and `RUST_LOG` are defined by this capability.

#### Scenario: Container with a configuration directory

- **WHEN** the driver is started with `UC_CONFIG_HOME=/config`
- **THEN** a setup stores its settings in `/config`

### Requirement: The driver does not start with settings it cannot use

The driver SHALL end with an error, without serving a Remote, when a value of the environment
cannot be read as the number or the switch its setting needs, when both listeners are switched
off, when the secure listener is on without both certificate files named, when one of the two
files is missing or cannot be read as a certificate or a key, or when an address and port cannot
be opened.

#### Scenario: Port that is not a number

- **WHEN** the driver is started with `UC_INTEGRATION_HTTP_PORT=abc`
- **THEN** it ends with an error and does not listen

#### Scenario: Certificate file missing

- **GIVEN** the secure listener is on and `UC_INTEGRATION_CERTS_PUBLIC` names a file that does not exist
- **WHEN** the driver is started
- **THEN** it ends with an error that says that the certificates were not found

#### Scenario: Port in use

- **WHEN** the driver is started while another program listens on its port
- **THEN** it ends with an error

### Requirement: Without a token every Remote is accepted and told so first

A driver without a configured access token SHALL accept every Remote, and SHALL send it the
response `authentication` with the request identifier 0 and the code 200 as the first message
of the connection, before the Remote has sent anything.

#### Scenario: First message

- **WHEN** a Remote has connected to a driver without a token
- **THEN** the first message it gets is `authentication` with `req_id` 0 and `code` 200

### Requirement: A silent Remote is disconnected

The driver SHALL send a Remote a WebSocket ping every 20 seconds and SHALL answer a ping of a
Remote with a pong. When a ping is due and the driver has received no text message, ping or pong
from the Remote for longer than 40 seconds, it SHALL close the connection with the close code
1001.

#### Scenario: Remote answers the pings

- **WHEN** a Remote answers every ping of the driver with a pong and sends nothing else
- **THEN** the connection stays open

#### Scenario: Remote that does not answer

- **WHEN** a Remote sends nothing for more than 40 seconds
- **THEN** the driver closes the connection with the code 1001 when its next ping is due

### Requirement: A frame of a Remote is limited to 128 KiB

The driver SHALL accept a WebSocket frame of a Remote of up to 128 KiB, and SHALL close the
connection when a Remote sends a larger frame.

#### Scenario: Frame above the limit

- **WHEN** a Remote sends a text frame of 200 KiB
- **THEN** the driver closes the connection

### Requirement: The driver advertises itself with mDNS

A driver built with advertisement support SHALL publish, when it starts, the mDNS service
`_uc-integration._tcp` with its driver identifier as instance name, its plain port, and the TXT
entries `name`, the English name of the driver, `developer`, the name of the developer,
`ws_path` with `/ws`, `pwd` with `false`, and `ver`, the version of the driver.

#### Scenario: Advertisement

- **WHEN** a driver of version 0.20.0, built with advertisement support, has started with its default settings
- **THEN** the network has the service `hass._uc-integration._tcp.local.` on port 8000, with the TXT entries `name=Home Assistant`, `ws_path=/ws`, `pwd=false` and `ver=0.20.0`

### Requirement: The advertisement can be switched off and never stops the driver

The driver SHALL NOT advertise itself when `UC_DISABLE_MDNS_PUBLISH` is `true` or `1`, or when
it was built without advertisement support; in the second case it SHALL log a warning. When the
advertisement cannot be published, the driver SHALL log an error and serve Remotes all the same.

#### Scenario: Switched off

- **WHEN** the driver is started with `UC_DISABLE_MDNS_PUBLISH=true`
- **THEN** it publishes no mDNS service and serves Remotes

#### Scenario: Another value

- **WHEN** the driver is started with `UC_DISABLE_MDNS_PUBLISH=yes`
- **THEN** it advertises itself

### Requirement: The advertisement is made by one of two libraries chosen at build time

A driver built with the in-process mDNS library SHALL advertise itself by its own, on the IPv4
addresses of its host that are not loopback addresses and under the host name of its host. A
driver built with the system library SHALL advertise itself through the mDNS service of the
operating system. A build with both SHALL use the system library.

#### Scenario: In-process library

- **GIVEN** a driver built with the in-process mDNS library on a host with one IPv4 and one IPv6 address
- **WHEN** it advertises itself
- **THEN** the service is published with the IPv4 address only

### Requirement: The driver logs to standard error at the level of RUST_LOG

The driver SHALL write its log to standard error, each line with the time, the level and its
origin. The level SHALL be the one in `RUST_LOG`, with the levels per origin that the variable
can name, and `info` without it. At its start the driver SHALL log its name and version, and
print each address it listens on to standard output.

#### Scenario: Default level

- **WHEN** the driver is started without `RUST_LOG`
- **THEN** it logs lines of the levels info, warn and error, and none of the level debug

#### Scenario: Debug for one origin

- **WHEN** the driver is started with `RUST_LOG=info,uc_intg_hass=debug`
- **THEN** it logs its own lines from the level debug on, and those of its libraries from info on

### Requirement: Messages of a Remote can be traced

With `UC_API_MSG_TRACING` set to `in`, `out` or `all`, the driver SHALL log the text messages it
receives from a Remote, sends to a Remote, or both, at the level debug, complete and with the
address and port of the Remote. Another value or none SHALL mean no tracing. The messages are
only in the log while the log level includes debug.

#### Scenario: Tracing of both directions

- **WHEN** the driver is started with `UC_API_MSG_TRACING=all` and `RUST_LOG=debug`, and a Remote sends `get_driver_version`
- **THEN** the log holds the request and the answer of the driver, each with the address of the Remote

#### Scenario: Tracing without the debug level

- **WHEN** the driver is started with `UC_API_MSG_TRACING=all` and without `RUST_LOG`
- **THEN** the log holds no message of a Remote

### Requirement: The address and the token of Home Assistant can come from the environment

The driver SHALL take the address of Home Assistant from `UC_HASS_URL` and the access token from
`UC_HASS_TOKEN`, before the stored settings, as `driver-configuration` defines. An empty variable
SHALL count as an empty value. No other setting for the connection to Home Assistant SHALL be taken from a
variable that starts with `UC_HASS_` and the name of that setting. When `UC_HASS_URL` is no URL with
the scheme `ws`, `wss`, `http` or `https`, the driver SHALL end with an error.

#### Scenario: Container without a setup

- **WHEN** the driver is started with `UC_HASS_URL=http://ha.example.com:8123/api/websocket` and `UC_HASS_TOKEN` with a token
- **THEN** it uses `ws://ha.example.com:8123/api/websocket` and that token, whatever the stored settings say

#### Scenario: Reconnect attempts from the environment

- **WHEN** the driver is started with `UC_HASS_RECONNECT_ATTEMPTS=5`
- **THEN** the variable has no effect

#### Scenario: Address that cannot be used

- **WHEN** the driver is started with `UC_HASS_URL=ha.example.com`
- **THEN** it ends with an error that names the variable, and does not listen
