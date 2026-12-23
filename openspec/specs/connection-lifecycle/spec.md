# connection-lifecycle Specification

## Purpose

The driver keeps one connection to a Home Assistant server. This capability defines when the
driver connects and disconnects, how long a connection attempt may take, when and how it
reconnects and when it gives up, how the heartbeat detects a dead connection, what the standby of
a Remote does, and what a Remote sees of all this as the device state. It also holds the defaults
of the connection settings. The messages exchanged with Home Assistant are defined by
`home-assistant-connection`, the stored settings by `driver-configuration`.

## Requirements

### Requirement: The driver connects when a Remote asks for it

The driver SHALL NOT connect to Home Assistant on its own when it starts. A configured driver
SHALL start to connect when a Remote sends a connect request while the device state is not
`CONNECTED`. It SHALL also connect at the end of a setup and after an aborted reconfiguration, as
`driver-setup` defines, and at the wake-up of a Remote, as this capability defines.

#### Scenario: Start of the driver

- **GIVEN** a configured driver that was just started
- **WHEN** no Remote has sent a connect request yet
- **THEN** the driver has no connection to Home Assistant and its device state is `DISCONNECTED`

#### Scenario: Connect request

- **GIVEN** a configured driver that is not connected
- **WHEN** a Remote sends a connect request
- **THEN** the driver opens one connection to Home Assistant, authenticates once, and reports `CONNECTING` and then `CONNECTED`

### Requirement: There is one connection at a time

The driver SHALL have at most one connection to Home Assistant. A connect request or a wake-up
that arrives while a connection exists, is being made or is being retried SHALL NOT start another
one.

#### Scenario: Connect requests in a row

- **WHEN** a Remote sends two connect requests in a row, and a third one once the driver is connected
- **THEN** Home Assistant sees one connection

### Requirement: A connect request is answered with the device state

After a connect request the driver SHALL send the Remote that asked the device state of that
moment, before the state of a connection the request starts is reported. A connect request while
the device state is `CONNECTED` SHALL change nothing else.

#### Scenario: Connect request of a connected driver

- **GIVEN** the device state is `CONNECTED`
- **WHEN** a Remote sends a connect request
- **THEN** it gets the device state `CONNECTED`, and the connection to Home Assistant is not touched

#### Scenario: Connect request of a disconnected driver

- **GIVEN** the device state is `DISCONNECTED`
- **WHEN** a Remote sends a connect request
- **THEN** it gets `DISCONNECTED` first, then `CONNECTING`

### Requirement: A connection uses the address, the token and the settings of its start

A connection the driver starts SHALL take the address, the access token and the connection
settings in effect at that moment, as `driver-configuration` defines. The reconnections the driver
makes on its own SHALL keep using them. A change SHALL take effect with the next connection that
is started after a disconnect, a standby, a setup, a rejected token or a given-up reconnection.

#### Scenario: Settings changed by a setup

- **GIVEN** a driver that is connected with a heartbeat interval of 20 seconds
- **WHEN** a setup is completed with an interval of 30 seconds
- **THEN** the connection that the end of the setup starts sends its heartbeat every 30 seconds

### Requirement: A connection attempt is limited in time

A connection attempt SHALL be limited to the larger of `request_timeout` and `connection_timeout`,
in seconds, from its start until Home Assistant has accepted the WebSocket connection. This covers
resolving the host name, connecting and TLS. An attempt that takes longer SHALL count as failed.

#### Scenario: Host that does not answer

- **GIVEN** a request timeout and a connection timeout of 6 seconds, and an address whose host does not answer
- **WHEN** the driver connects
- **THEN** the attempt fails after 6 seconds, and the driver tries again as for every failed attempt

#### Scenario: Longer connection timeout

- **GIVEN** a request timeout of 6 seconds and a connection timeout of 15 seconds
- **WHEN** the driver connects to a host that does not answer
- **THEN** the attempt fails after 15 seconds

### Requirement: The driver is connected once it is authenticated and gets entity changes

On a new connection the driver SHALL authenticate with the access token first. It SHALL report
the device state `CONNECTED` only when Home Assistant has accepted the token and the driver has
its source of entity changes: the confirmed subscription to the state changes of Home Assistant,
or the Home Assistant component that answered. Until then it SHALL NOT pass a request of a Remote
that needs Home Assistant on to it.

#### Scenario: Order of a connection

- **WHEN** the driver connects to a Home Assistant server without the component
- **THEN** it authenticates, subscribes to the state changes once, and reports `CONNECTED` after the subscription is confirmed

#### Scenario: Command while connecting

- **GIVEN** the device state is `CONNECTING`
- **WHEN** a Remote sends an entity command
- **THEN** the command is not sent to Home Assistant

### Requirement: The device state mirrors the connection to Home Assistant

The device state SHALL be `DISCONNECTED` from the start of the driver and after a disconnect
request, a standby that disconnects and the start of a setup; `CONNECTING` from the start of a
connection until it is usable, and again from the loss of a usable connection until the next one
is usable; `CONNECTED` while the connection is usable; and `ERROR` when the driver has given up
reconnecting, when Home Assistant rejected the token, or when a connection cannot be started.

#### Scenario: States of a first connection

- **GIVEN** a configured driver after its start
- **WHEN** a Remote sends a connect request and Home Assistant accepts the connection
- **THEN** the device state goes from `DISCONNECTED` to `CONNECTING` to `CONNECTED`

### Requirement: The device state is sent to the Remotes that are awake

The driver SHALL send the device state to every connected Remote that is not in standby each time
it sets the state, to a Remote when that Remote connects to the driver, and to a Remote that asks
for it. It SHALL NOT send it to a Remote in standby, and SHALL NOT send that Remote the states it
missed later.

#### Scenario: Remote connects to a connected driver

- **GIVEN** the device state is `CONNECTED`
- **WHEN** another Remote connects to the driver
- **THEN** that Remote gets the device state `CONNECTED`

#### Scenario: Request for the device state

- **WHEN** a Remote asks for the device state while the driver reconnects
- **THEN** it gets the device state `CONNECTING`

### Requirement: A lost connection is made again

When a connection ends that the driver did not close for good, the driver SHALL connect again by
itself: when the connection breaks, when Home Assistant closes it, and when the driver closes it
because of a failure this capability names. The new connection SHALL authenticate and get its
entity changes again. A usable connection that is lost SHALL be reported as `CONNECTING`.

#### Scenario: Connection breaks

- **GIVEN** the device state is `CONNECTED`
- **WHEN** the connection to Home Assistant breaks without a close
- **THEN** the Remote gets `CONNECTING`, the driver connects, authenticates and subscribes again, and the Remote gets `CONNECTED`

#### Scenario: Connection lost before it is usable

- **GIVEN** the device state is `CONNECTING`
- **WHEN** the connection is lost before the driver is authenticated
- **THEN** the device state stays `CONNECTING` and the driver tries again

### Requirement: A failed connection attempt is repeated

When a connection attempt fails, the driver SHALL try again after the reconnect delay, as long as
it has not given up and has not been asked to disconnect. The device state SHALL stay `CONNECTING`
meanwhile.

#### Scenario: Home Assistant is down and comes back

- **GIVEN** a Home Assistant server that refuses connections
- **WHEN** a Remote sends a connect request, and the server accepts connections again after three failed attempts
- **THEN** the device state is `CONNECTING` during the attempts and `CONNECTED` once the server is back

### Requirement: The reconnect delay grows from the initial to the maximum delay

The first attempt of a connection SHALL be made at once. The first retry SHALL follow after
`reconnect.duration_ms`; each further delay SHALL be the delay before times
`reconnect.backoff_factor`, up to `reconnect.duration_max_ms`. Each delay SHALL be shortened at
random by up to a fifth. A maximum below the initial delay SHALL count as the initial delay.

#### Scenario: Default delays

- **GIVEN** the default reconnect settings, and a Home Assistant server that stays down
- **WHEN** the driver connects
- **THEN** the retries follow after at most 1 second, 1.5 seconds, 2.25 seconds and so on, and never more than 30 seconds apart

#### Scenario: Maximum below the initial delay

- **GIVEN** `reconnect.duration_ms` 300 and `reconnect.duration_max_ms` 200
- **WHEN** a Remote sends a connect request
- **THEN** the driver connects, and a retry would follow after at most 300 milliseconds

### Requirement: The reconnect delay starts over after a connection that lasted

The series of delays and the count of failed retries SHALL start over when a connection has been
open for 30 seconds, and with every connection the driver starts anew. After a connection that
was open for a shorter time, the series and the count SHALL go on where they were.

#### Scenario: Connection that drops again at once

- **GIVEN** a Home Assistant server that accepts a connection and drops it after a second, again and again
- **WHEN** the driver reconnects
- **THEN** the delay before each new attempt grows as after failed attempts

#### Scenario: Connection that lasted

- **GIVEN** a connection that was open for a minute
- **WHEN** it breaks
- **THEN** the first retry follows after the initial delay

### Requirement: The driver gives up after the configured number of retries

With `reconnect.attempts` above 0, the driver SHALL make at most that many retries, counted as
the requirement before defines. When one more would be due, it SHALL give up: make no further
attempt and report the device state `ERROR`. With the value 0 it SHALL retry without a limit.
After it gave up, whatever makes the driver connect next SHALL start a new connection, with the
full number of retries.

#### Scenario: Two retries

- **GIVEN** `reconnect.attempts` 2, and a Home Assistant server that refuses connections
- **WHEN** a Remote sends a connect request
- **THEN** the driver makes three attempts, the first one and two retries, then reports `ERROR` and makes no more

#### Scenario: Connect request after giving up

- **GIVEN** the driver gave up and the server accepts connections again
- **WHEN** a Remote sends a connect request
- **THEN** the driver connects and reports `CONNECTED`

### Requirement: A rejected access token is not tried again

When Home Assistant rejects the access token, the driver SHALL report the device state `ERROR`,
close the connection and SHALL NOT reconnect by itself. Whatever makes the driver connect next
SHALL start a new connection, with the token in effect at that moment.

#### Scenario: Invalid token

- **GIVEN** an access token Home Assistant does not accept
- **WHEN** a Remote sends a connect request
- **THEN** the driver authenticates once, reports `ERROR`, and Home Assistant sees no further connection

### Requirement: A connection the driver cannot use is closed and made again

The driver SHALL reconnect, as after a lost connection, when the connection ended because Home
Assistant sent a message the driver cannot read or one above the maximum frame size, or because
Home Assistant refused the subscription to the state changes or the request for the entity
states. The messages and the close codes are defined by `home-assistant-connection`.

#### Scenario: Message that is not JSON

- **GIVEN** a Home Assistant server that sends a text that is not JSON after the authentication
- **WHEN** the driver connects
- **THEN** the server gets a close with the code 1007, and the driver connects again and reports `CONNECTED`

#### Scenario: Message above the maximum frame size

- **GIVEN** `max_frame_size_kb` 1
- **WHEN** Home Assistant sends a message of 1400 bytes in two frames of 700 bytes
- **THEN** the connection ends, and the driver connects again and reports `CONNECTED`

### Requirement: A disconnect request closes the connection for good

On a disconnect request of a Remote the driver SHALL report the device state `DISCONNECTED`, close
the connection to Home Assistant with a normal closure (close code 1000), end an attempt that
runs and make no retry. It SHALL stay disconnected until something makes it connect again.

#### Scenario: Disconnect of a connected driver

- **GIVEN** the device state is `CONNECTED`
- **WHEN** a Remote sends a disconnect request
- **THEN** the Remote gets `DISCONNECTED`, Home Assistant gets a close with the code 1000, and no new connection follows

#### Scenario: Disconnect while the driver retries

- **GIVEN** the driver retries a server that refuses connections
- **WHEN** a Remote sends a disconnect request
- **THEN** the device state is `DISCONNECTED` and the attempts stop

#### Scenario: Connect after a disconnect

- **GIVEN** a driver that was disconnected by a request
- **WHEN** a Remote sends a connect request
- **THEN** the driver makes a new connection and reports `CONNECTED`

### Requirement: Standby disconnects and wake-up connects when the setting says so

With `disconnect_in_standby` true, the driver SHALL do what a disconnect request does when a
Remote enters standby. When that Remote leaves standby, the driver SHALL start to connect and
send it the device state of that moment.

#### Scenario: Standby and wake-up

- **GIVEN** `disconnect_in_standby` is true and the device state is `CONNECTED`
- **WHEN** the Remote enters standby and leaves it later
- **THEN** Home Assistant gets a close with the code 1000 at the standby, and a new connection that authenticates and subscribes again at the wake-up

### Requirement: Without the setting the connection stays through standby

With `disconnect_in_standby` false, the standby of a Remote SHALL NOT change the connection to
Home Assistant: it stays open, is watched by the heartbeat and is made again when it is lost. At
the wake-up of the Remote the driver SHALL do nothing: it SHALL NOT connect and SHALL NOT send
the device state.

#### Scenario: Standby of a Remote with an external driver

- **GIVEN** `disconnect_in_standby` is false and the device state is `CONNECTED`
- **WHEN** the Remote enters standby and leaves it later
- **THEN** Home Assistant sees the same connection all the time, and the Remote gets no device state at its wake-up

### Requirement: The connection does not depend on a connected Remote

The driver SHALL keep its connection to Home Assistant, with its heartbeat and its reconnections,
when a Remote closes its connection to the driver, also when no Remote is connected anymore.

#### Scenario: The only Remote disconnects from the driver

- **GIVEN** one connected Remote and the device state `CONNECTED`
- **WHEN** the Remote closes its connection to the driver without a disconnect request
- **THEN** the connection to Home Assistant stays open

### Requirement: The heartbeat uses ping messages of Home Assistant by default

With `heartbeat.ping_frames` false, the driver SHALL send Home Assistant a ping message of its
WebSocket API every `heartbeat.interval_sec` seconds while the connection is open. When a ping is
due and the last answer, or the start of the connection, is longer ago than
`heartbeat.timeout_sec`, the driver SHALL close the connection and reconnect, as after a lost
connection.

#### Scenario: Pings are answered

- **GIVEN** an interval of 20 seconds and a timeout of 40 seconds
- **WHEN** Home Assistant answers every ping
- **THEN** a ping message is sent every 20 seconds, and the connection and the device state `CONNECTED` stay

#### Scenario: Pings are not answered

- **GIVEN** an interval of 20 seconds and a timeout of 40 seconds
- **WHEN** Home Assistant stops answering pings
- **THEN** the driver closes the connection when a ping is due more than 40 seconds after the last answer, reports `CONNECTING` and connects again

### Requirement: The heartbeat can use WebSocket ping frames

With `heartbeat.ping_frames` true, the driver SHALL send a WebSocket ping frame every
`heartbeat.interval_sec` seconds and no ping message. Any frame from Home Assistant SHALL count as
the answer to a ping. When as many pings in a row stayed unanswered as intervals are needed to
cover `heartbeat.timeout_sec`, at least one, the connection SHALL end and be made again.

#### Scenario: Ping frames are answered

- **GIVEN** `heartbeat.ping_frames` is true
- **WHEN** the driver is connected for several intervals
- **THEN** Home Assistant gets no ping message, and the connection and the device state `CONNECTED` stay

#### Scenario: Silent connection

- **GIVEN** `heartbeat.ping_frames` is true, an interval of 20 seconds and a timeout of 40 seconds
- **WHEN** nothing arrives from Home Assistant anymore
- **THEN** the connection ends after two unanswered pings and the driver connects again

### Requirement: An interval of 0 switches the heartbeat off

With a heartbeat interval of 0 the driver SHALL send neither ping messages nor ping frames, and
SHALL NOT end a connection because Home Assistant is silent.

#### Scenario: Heartbeat switched off

- **GIVEN** a connection that was started with a heartbeat interval of 0
- **WHEN** Home Assistant sends nothing for a long time
- **THEN** the driver sends no ping and keeps the connection

### Requirement: Defaults of the connection settings

A connection setting that no source holds SHALL have its default: `connection_timeout` 6 and
`request_timeout` 6 seconds; `max_frame_size_kb` 5120; `reconnect.attempts` 0, which means no
limit, `reconnect.duration_ms` 1000, `reconnect.duration_max_ms` 30000 and
`reconnect.backoff_factor` 1.5; `heartbeat.interval_sec` 20, `heartbeat.timeout_sec` 40 and
`heartbeat.ping_frames` false; `disconnect_in_standby` true; `disable_cert_validation` false.

#### Scenario: Driver without stored connection settings

- **GIVEN** an address and a token from the environment and no other source of settings
- **WHEN** the driver connects
- **THEN** it retries without a limit, sends a ping message every 20 seconds, and disconnects when a Remote enters standby

### Requirement: What waits for Home Assistant ends with the connection

When a connection ends, the driver SHALL drop the requests that wait for an answer of Home
Assistant and the voice sessions of that connection, and SHALL NOT repeat them on the next one.
It SHALL keep what it knows of the Remote, the subscribed entities, the name and the language of
the Remote, and use it again on the next connection.

#### Scenario: Connection lost while a request waits

- **GIVEN** a request of a Remote that waits for an answer of Home Assistant
- **WHEN** the connection breaks and is made again
- **THEN** the request is not sent to Home Assistant again, and the driver follows the same subscribed entities as before

### Requirement: The clock difference to Home Assistant outlives a connection

What the driver has learned about the difference between its clock and the clock of the Home
Assistant server, which `media-player-entity` uses, SHALL be kept when the connection ends and
SHALL be used by the next connection from its start, until the driver stops.

#### Scenario: Wake-up after a standby that disconnected

- **GIVEN** a driver that learned the clock difference, and a Remote that enters standby with `disconnect_in_standby` true
- **WHEN** the Remote wakes up and the driver reads the entity states over the new connection
- **THEN** the times in these states are converted with the clock difference learned before
