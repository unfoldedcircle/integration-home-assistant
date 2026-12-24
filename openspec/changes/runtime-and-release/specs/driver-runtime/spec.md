# Spec Delta

## ADDED Requirements

### Requirement: A driver with a token serves only Remotes that know it

With a token in `UC_INTEGRATION_WEBSOCKET_TOKEN`, the driver SHALL serve only a Remote that gives this token, in the header `auth-token` of its connection request or with the message `auth`. It SHALL answer a connection request with another token with the HTTP status 401, and close a connection that has not authenticated within 10 seconds. The token SHALL NOT be in the log.

#### Scenario: Remote with the token

- **GIVEN** the driver was started with `UC_INTEGRATION_WEBSOCKET_TOKEN=s3cret`
- **WHEN** a Remote connects with the header `auth-token: s3cret`
- **THEN** the connection is accepted

#### Scenario: Remote with another token

- **GIVEN** the driver was started with `UC_INTEGRATION_WEBSOCKET_TOKEN=s3cret`
- **WHEN** a Remote connects with the header `auth-token: other`
- **THEN** the connection request is answered with 401

### Requirement: A stopped driver closes its connections

When the driver is asked to end, with SIGTERM or Ctrl-C, it SHALL withdraw its advertisement, close the connection of every Remote with the close code 1001, and end within 5 seconds, with the exit code 0.

#### Scenario: Stopped container

- **GIVEN** a Remote is connected to the driver in a container
- **WHEN** the container is stopped
- **THEN** the connection of the Remote ends with the close code 1001, and the driver ends with the exit code 0

## MODIFIED Requirements

### Requirement: Remotes connect to port 8000

Without other settings the driver SHALL listen on all IPv4 addresses of its host, on port 8000, for plain WebSocket connections, and SHALL accept a WebSocket connection on any path. It SHALL serve several Remotes at the same time, with up to 10 connections.

#### Scenario: Remote connects

- **WHEN** a Remote opens a WebSocket connection to `ws://<host>:8000/ws`
- **THEN** the connection is accepted

#### Scenario: Another path

- **WHEN** a client asks for a WebSocket connection on the path `/`
- **THEN** the connection is accepted

### Requirement: Address and port follow the environment

The driver SHALL listen on the IP address in `UC_INTEGRATION_INTERFACE` and the port in `UC_INTEGRATION_HTTP_PORT`. An empty variable SHALL count as not set. The driver SHALL have no secure listener: `UC_INTEGRATION_HTTP_ENABLED`, `UC_INTEGRATION_HTTPS_ENABLED`, `UC_INTEGRATION_HTTPS_PORT` and the variables of the certificate files SHALL have no effect.

#### Scenario: Local interface only

- **WHEN** the driver is started with `UC_INTEGRATION_INTERFACE=127.0.0.1` and `UC_INTEGRATION_HTTP_PORT=8100`
- **THEN** it accepts Remotes on `127.0.0.1` port 8100 only

#### Scenario: Secure listener switched off explicitly

- **WHEN** the driver is started with `UC_INTEGRATION_HTTPS_ENABLED=false`
- **THEN** it serves plain WebSocket only

### Requirement: The driver takes its other environment variables as their capabilities define

The driver SHALL take `UC_CONFIG_HOME`, `UC_USER_CFG_FILENAME` and `UC_TOKENS_HOME` as `driver-configuration` defines, `UC_SETUP_TIMEOUT` as `driver-setup` defines, and `UC_DISABLE_CERT_VERIFICATION` and `UC_HASS_MSG_TRACING` as `home-assistant-connection` defines. `UC_INTEGRATION_WEBSOCKET_TOKEN`, `UC_DISABLE_MDNS_PUBLISH`, `UC_MDNS_LOCAL_HOSTNAME`, `UC_API_MSG_TRACING`, `UC_LOG_LEVEL` and `RUST_LOG` are defined by this capability.

#### Scenario: Container with a configuration directory

- **WHEN** the driver is started with `UC_CONFIG_HOME=/config`
- **THEN** a setup stores its settings in `/config`

### Requirement: The driver does not start with settings it cannot use

The driver SHALL end with an error that names the variable, without serving a Remote, when `UC_INTEGRATION_INTERFACE` is no IP address or `UC_INTEGRATION_HTTP_PORT` no port number. It SHALL end with an error as well when the address and port cannot be opened.

#### Scenario: Port that is not a number

- **WHEN** the driver is started with `UC_INTEGRATION_HTTP_PORT=abc`
- **THEN** it ends with an error and does not listen

#### Scenario: Host name instead of an address

- **WHEN** the driver is started with `UC_INTEGRATION_INTERFACE=localhost`
- **THEN** it ends with an error that names the variable

#### Scenario: Certificate file missing

- **WHEN** the driver is started with `UC_INTEGRATION_HTTPS_ENABLED=true` and no certificate files
- **THEN** it starts and serves plain WebSocket on its port

#### Scenario: Port in use

- **WHEN** the driver is started while another program listens on its port
- **THEN** it ends with an error

### Requirement: Without a token every Remote is accepted and told so first

A driver without a configured access token SHALL accept every Remote, and SHALL send it the response `authentication` with the request identifier 0, the code 200, and the name and the versions of the driver, as the first message of the connection, before the Remote has sent anything.

#### Scenario: First message

- **WHEN** a Remote has connected to a driver without a token
- **THEN** the first message it gets is `authentication` with `req_id` 0 and `code` 200

### Requirement: A silent Remote is disconnected

The driver SHALL send a Remote a WebSocket ping every 20 seconds and SHALL answer a ping of a Remote with a pong. When it has received nothing from the Remote for 40 seconds, it SHALL close the connection.

#### Scenario: Remote answers the pings

- **WHEN** a Remote answers every ping of the driver with a pong and sends nothing else
- **THEN** the connection stays open

#### Scenario: Remote that does not answer

- **WHEN** a Remote sends nothing for 40 seconds
- **THEN** the driver closes the connection

### Requirement: A message of a Remote is limited to 256 KiB

The driver SHALL accept a WebSocket message of a Remote of up to 256 KiB, and SHALL close the connection when a Remote sends a larger one.

#### Scenario: Frame above the limit

- **WHEN** a Remote sends a text frame of 300 KiB
- **THEN** the driver closes the connection

### Requirement: The driver advertises itself with mDNS

A driver built with the advertisement SHALL publish, while it runs, the mDNS service `_uc-integration._tcp` with its driver identifier as instance name, its port, and the TXT entries `name`, the English name of the driver, `developer`, the name of the developer, `ver`, the version of the driver, `ver_api`, the version of the Integration API, and `pwd`, `true` if a token is configured. The host name SHALL be the one in `UC_MDNS_LOCAL_HOSTNAME`, or else the driver identifier.

#### Scenario: Advertisement

- **WHEN** a driver of version 0.30.0, built with the advertisement, has started with its default settings
- **THEN** the network has the service `hass._uc-integration._tcp.local.` on port 8000 of the host `hass.local`, with the TXT entries `name=Home Assistant`, `pwd=false` and `ver=0.30.0`

### Requirement: The advertisement can be switched off and never stops the driver

The driver SHALL NOT advertise itself when `UC_DISABLE_MDNS_PUBLISH` is `true` or `1`, or when it was built without the advertisement. When the advertisement cannot be published, the driver SHALL log a warning and serve Remotes all the same.

#### Scenario: Switched off

- **WHEN** the driver is started with `UC_DISABLE_MDNS_PUBLISH=true`
- **THEN** it publishes no mDNS service and serves Remotes

#### Scenario: Another value

- **WHEN** the driver is started with `UC_DISABLE_MDNS_PUBLISH=yes`
- **THEN** it advertises itself

### Requirement: The driver logs at the level of RUST_LOG

The driver SHALL write its log to standard output, each line with the time, the level and its origin, or to the systemd journal, with the priority of the level, when systemd runs it. The level SHALL be the one in `RUST_LOG`, with the levels per origin that the variable can name, or else the one in `UC_LOG_LEVEL`, and `info` without both. At its start the driver SHALL log its identifier, its version and the address it listens on.

#### Scenario: Default level

- **WHEN** the driver is started without `RUST_LOG`
- **THEN** it logs lines of the levels info, warn and error, and none of the level debug

#### Scenario: Debug for one origin

- **WHEN** the driver is started with `RUST_LOG=info,intg_hass=debug`
- **THEN** it logs its own lines from the level debug on, and those of its libraries from info on

### Requirement: Messages of a Remote can be traced

With `UC_API_MSG_TRACING` set to `in`, `out` or `all`, the driver SHALL log the text messages it receives from a Remote, sends to a Remote, or both, at the level debug and with their connection. It SHALL replace tokens, passwords and every value entered in a setup with `***`, and a text of more than 256 characters with its length. Another value or none SHALL mean no tracing. The messages are only in the log while the log level includes debug.

#### Scenario: Tracing of both directions

- **WHEN** the driver is started with `UC_API_MSG_TRACING=all` and `RUST_LOG=debug`, and a Remote sends `get_driver_version`
- **THEN** the log holds the request and the answer of the driver, each with the connection of the Remote

#### Scenario: Tracing without the debug level

- **WHEN** the driver is started with `UC_API_MSG_TRACING=all` and without `RUST_LOG`
- **THEN** the log holds no message of a Remote

#### Scenario: Access token in a setup

- **WHEN** a user enters the access token of Home Assistant in the setup while all messages are traced
- **THEN** the log does not hold the token

## REMOVED Requirements

### Requirement: The secure listener serves the same endpoint with a certificate from two files

**Reason**: Nobody is known to use it, and its files could be named conveniently only in the read-only configuration file, which is gone (D-DR-8).

**Migration**: Remotes connect to the plain listener. An external driver that has to be reached with `wss` gets a reverse proxy in front of it.

### Requirement: The advertisement is made by one of two libraries chosen at build time

**Reason**: The SDK advertises the driver with one library, in the process (D-DR-15).

**Migration**: Who builds the driver uses the feature `mdns` instead of `zeroconf` or `mdns-sd`.

## RENAMED Requirements

- FROM: `### Requirement: Remotes connect to the path /ws on port 8000`
- TO: `### Requirement: Remotes connect to port 8000`
- FROM: `### Requirement: Address and ports follow the environment`
- TO: `### Requirement: Address and port follow the environment`
- FROM: `### Requirement: A frame of a Remote is limited to 128 KiB`
- TO: `### Requirement: A message of a Remote is limited to 256 KiB`
- FROM: `### Requirement: The driver logs to standard error at the level of RUST_LOG`
- TO: `### Requirement: The driver logs at the level of RUST_LOG`
