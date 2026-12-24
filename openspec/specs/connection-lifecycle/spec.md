# connection-lifecycle Specification

## Purpose

The driver keeps one connection to a Home Assistant server. This capability defines when the
driver connects and disconnects, how long a connection attempt may take, when and how it
reconnects and when it gives up, how the heartbeat detects a dead connection, what the standby of
a Remote does, and what a Remote sees of all this as the device state. It also holds the defaults
of the connection settings. The messages exchanged with Home Assistant are defined by
`home-assistant-connection`, the stored settings by `driver-configuration`.

## Requirements

### Requirement: There is one connection at a time

The driver SHALL have at most one connection to Home Assistant. A connect request, a wake-up or another Remote that arrives while a
connection exists or is being made SHALL NOT start another one.

#### Scenario: Connect requests in a row

- **WHEN** a Remote sends two connect requests in a row, and a third one once the driver is connected
- **THEN** Home Assistant sees one connection

### Requirement: A connection uses the address, the token and the settings of its start

A connection the driver starts SHALL take the address, the access token and the connection
settings in effect at that moment, as `driver-configuration` defines. The reconnections the driver
makes on its own SHALL keep using them. A change SHALL take effect with the next connection that
is started after a disconnect, a standby, a setup or a rejected token.

#### Scenario: Settings changed by a setup

- **GIVEN** a driver that is connected with a heartbeat interval of 20 seconds
- **WHEN** a setup is completed with an interval of 30 seconds
- **THEN** the connection that the end of the setup starts sends its heartbeat every 30 seconds

#### Scenario: Token changed by the Remote

- **GIVEN** a connected driver, and a Remote that provides a new token
- **WHEN** the connection breaks, and later the Remote enters standby and wakes up
- **THEN** the driver reconnects with the token it had, and uses the new token after the wake-up

#### Scenario: Address changed while Home Assistant cannot be reached

- **GIVEN** a driver that retries an address that refuses connections, and a Remote that provides another address
- **WHEN** the Remote enters standby and wakes up
- **THEN** the driver connects to the new address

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

On a new connection the driver SHALL authenticate with the access token first. The connection SHALL count as usable only when Home
Assistant has accepted the token and the driver has its source of entity changes: the confirmed subscription to the state
changes of Home Assistant, or the Home Assistant component that answered. Until then the driver SHALL NOT pass a request of a
Remote that needs Home Assistant on to it.

#### Scenario: Order of a connection

- **WHEN** the driver connects to a Home Assistant server without the component
- **THEN** it authenticates, subscribes to the state changes once, and uses the connection after the subscription is confirmed

#### Scenario: Command while connecting

- **GIVEN** a connection that is authenticated and whose subscription is not confirmed
- **WHEN** a Remote sends an entity command
- **THEN** the command is not sent to Home Assistant before the confirmation

### Requirement: A lost connection is made again

When a connection ends that the driver did not close for good, the driver SHALL connect again by
itself: when the connection breaks, when Home Assistant closes it, and when the driver closes it
because of a failure this capability names. The new connection SHALL authenticate and get its
entity changes again.

#### Scenario: Connection breaks

- **GIVEN** a usable connection
- **WHEN** the connection to Home Assistant breaks without a close
- **THEN** the driver connects, authenticates and subscribes again

#### Scenario: Connection lost before it is usable

- **GIVEN** a connection that is not authenticated yet
- **WHEN** it is lost
- **THEN** the driver tries again

### Requirement: A failed connection attempt is repeated

When a connection attempt fails, the driver SHALL try again after the reconnect delay, without a limit, as long as a Remote is
awake that has not asked it to disconnect. The setting `reconnect.attempts` SHALL have no effect.

#### Scenario: Home Assistant is down and comes back

- **GIVEN** a Home Assistant server that refuses connections, and `reconnect.attempts` 2
- **WHEN** a Remote connects, and the server accepts connections again after five failed attempts
- **THEN** the driver is connected once the server is back

### Requirement: The reconnect delay grows from the initial to the maximum delay

The first attempt SHALL be made at once. The first retry SHALL follow `reconnect.duration_ms` after the start of the attempt that
failed, or after the end of the connection that was lost; each further delay SHALL be the delay before times
`reconnect.backoff_factor`, up to `reconnect.duration_max_ms`. Each delay SHALL be shortened at
random by up to a fifth. A maximum below the initial delay SHALL count as the initial delay.

#### Scenario: Default delays

- **GIVEN** the default reconnect settings, and a Home Assistant server that refuses connections
- **WHEN** the driver connects
- **THEN** the retries follow after at most 1 second, 1.5 seconds, 2.25 seconds and so on, and never more than 30 seconds apart

#### Scenario: Maximum below the initial delay

- **GIVEN** `reconnect.duration_ms` 3000 and `reconnect.duration_max_ms` 2000
- **WHEN** the driver tries again
- **THEN** each retry follows after at most 3 seconds

### Requirement: The reconnect delay starts over after a connection that lasted

After a connection that was usable for 30 seconds or more, the first retry SHALL be made at once, and the series of delays SHALL start
over. After a connection that was usable for a shorter time, the series SHALL go on where it was. When a Remote wakes up or asks
to connect again while the driver waits for its next attempt, the attempt SHALL be made at once and the series SHALL start over.

#### Scenario: Connection that drops again at once

- **GIVEN** a Home Assistant server that accepts a connection and drops it after a second, again and again
- **WHEN** the driver reconnects
- **THEN** the delay before each new attempt grows as after failed attempts

#### Scenario: Connection that lasted

- **GIVEN** a connection that was usable for a minute
- **WHEN** it breaks
- **THEN** the driver connects again at once, and if that fails, after the initial delay

### Requirement: A rejected access token is not tried again

When Home Assistant rejects the access token, the driver SHALL close the connection and SHALL NOT reconnect by itself. When a Remote
wakes up, connects to the driver or asks it to connect after that, it SHALL make one new connection,
with the token in effect at that moment. A request that comes while the token is being rejected SHALL NOT make another one.

#### Scenario: Invalid token

- **GIVEN** an access token Home Assistant does not accept
- **WHEN** a Remote connects to the driver
- **THEN** the driver authenticates once, and Home Assistant sees no further connection

#### Scenario: Connect request after the token was replaced

- **GIVEN** a driver whose token was rejected, and a Remote that provides a valid one afterwards
- **WHEN** the Remote asks the driver to connect again
- **THEN** the driver connects with the new token

#### Scenario: Connect request during the attempt

- **GIVEN** an access token Home Assistant does not accept
- **WHEN** a Remote wakes up and asks the driver to connect before Home Assistant has rejected the token
- **THEN** the driver authenticates once

### Requirement: A connection the driver cannot use is closed and made again

The driver SHALL reconnect, as after a lost connection, when the connection ended because Home
Assistant sent a message the driver cannot read or one above the maximum frame size, or because
Home Assistant refused the subscription to the state changes or the request for the entity
states. The messages and the close codes are defined by `home-assistant-connection`.

#### Scenario: Message that is not JSON

- **GIVEN** a Home Assistant server that sends a text that is not JSON after the authentication
- **WHEN** the driver connects
- **THEN** the server gets a close with the code 1007, and the driver connects again

#### Scenario: Message above the maximum frame size

- **GIVEN** `max_frame_size_kb` 1
- **WHEN** Home Assistant sends a message of 1400 bytes in two frames of 700 bytes
- **THEN** the connection ends, and the driver connects again

### Requirement: A disconnect request closes the connection for good

On a disconnect request of the only Remote that is awake, the driver SHALL close
the connection to Home Assistant with a normal closure (close code 1000), end an attempt that
runs and make no retry. It SHALL stay disconnected until a Remote asks it to connect or another one connects to it.

#### Scenario: Disconnect of a connected driver

- **GIVEN** a usable connection
- **WHEN** a Remote sends a disconnect request
- **THEN** Home Assistant gets a close with the code 1000, and no new connection follows

#### Scenario: Disconnect while the driver retries

- **GIVEN** the driver retries a server that refuses connections
- **WHEN** a Remote sends a disconnect request
- **THEN** the attempts stop

#### Scenario: Connect after a disconnect

- **GIVEN** a driver that was disconnected by a request
- **WHEN** a Remote sends a connect request
- **THEN** the driver makes a new connection

### Requirement: The heartbeat uses ping messages of Home Assistant by default

With `heartbeat.ping_frames` false, the driver SHALL send Home Assistant a ping message of its
WebSocket API every `heartbeat.interval_sec` seconds while the connection is open. When a ping is
due and the last answer, or the start of the connection, is longer ago than
`heartbeat.timeout_sec`, the driver SHALL close the connection and reconnect, as after a lost
connection.

#### Scenario: Pings are answered

- **GIVEN** an interval of 20 seconds and a timeout of 40 seconds
- **WHEN** Home Assistant answers every ping
- **THEN** a ping message is sent every 20 seconds, and the connection stays

#### Scenario: Pings are not answered

- **GIVEN** an interval of 20 seconds and a timeout of 40 seconds
- **WHEN** Home Assistant stops answering pings
- **THEN** the driver closes the connection when a ping is due more than 40 seconds after the last answer, and connects again

### Requirement: The heartbeat can use WebSocket ping frames

With `heartbeat.ping_frames` true, the driver SHALL send a WebSocket ping frame every
`heartbeat.interval_sec` seconds and no ping message. Any frame from Home Assistant SHALL count as
the answer to a ping. When as many pings in a row stayed unanswered as intervals are needed to
cover `heartbeat.timeout_sec`, at least one, the connection SHALL end and be made again.

#### Scenario: Ping frames are answered

- **GIVEN** `heartbeat.ping_frames` is true
- **WHEN** the driver is connected for several intervals
- **THEN** Home Assistant gets no ping message, and the connection stays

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
`request_timeout` 6 seconds; `max_frame_size_kb` 5120; `reconnect.attempts` 0, `reconnect.duration_ms` 1000,
`reconnect.duration_max_ms` 30000 and
`reconnect.backoff_factor` 1.5; `heartbeat.interval_sec` 20, `heartbeat.timeout_sec` 40 and
`heartbeat.ping_frames` false; `disconnect_in_standby` true; `disable_cert_validation` false.

#### Scenario: Driver without stored connection settings

- **GIVEN** an address and a token from the environment and no other source of settings
- **WHEN** the driver connects
- **THEN** it sends a ping message every 20 seconds, and a retry follows a failed attempt after at most 1 second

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

- **GIVEN** a driver that learned the clock difference, and a Remote that enters standby
- **WHEN** the Remote wakes up and the driver reads the entity states over the new connection
- **THEN** the times in these states are converted with the clock difference learned before

### Requirement: The driver is connected while a Remote is awake

A configured driver SHALL be connected to Home Assistant while at least one Remote is connected to it, is not in standby and has
not asked it to disconnect. It SHALL start to connect as soon as that is so, also without a connect request and without an
entity. When it is no longer so, the driver SHALL close the connection with a normal closure (close code 1000), end an attempt
that runs and make no retry. It SHALL NOT connect when no Remote is there.

#### Scenario: Start of the driver

- **GIVEN** a configured driver that was just started
- **WHEN** no Remote has connected to it yet
- **THEN** the driver has no connection to Home Assistant

#### Scenario: A Remote connects

- **GIVEN** a configured driver without a Remote
- **WHEN** a Remote connects to the driver
- **THEN** the driver opens one connection to Home Assistant and authenticates once

#### Scenario: The only Remote is gone

- **GIVEN** one connected Remote and an open connection to Home Assistant
- **WHEN** the Remote closes its connection to the driver without a disconnect request
- **THEN** Home Assistant gets a close with the code 1000

#### Scenario: One of two Remotes sleeps

- **GIVEN** two connected Remotes that are awake
- **WHEN** one of them enters standby
- **THEN** the connection to Home Assistant stays open

### Requirement: A standby disconnects and the wake-up connects

When the last Remote that is awake enters standby, the driver SHALL disconnect from Home Assistant. When a Remote leaves standby,
it SHALL connect again. The setting `disconnect_in_standby` SHALL have no effect.

#### Scenario: Standby and wake-up

- **GIVEN** an open connection to Home Assistant, and `disconnect_in_standby` false
- **WHEN** the Remote enters standby and leaves it later
- **THEN** Home Assistant gets a close with the code 1000 at the standby, and a new connection that authenticates and subscribes again at the wake-up

### Requirement: The device state is the one of the driver

The device state SHALL be `CONNECTED` for as long as the driver runs, whatever the connection to Home Assistant does. The driver
SHALL send it to a Remote that sends a connect request or asks for it.

#### Scenario: Home Assistant cannot be reached

- **GIVEN** a driver that cannot reach Home Assistant
- **WHEN** a Remote asks for the device state
- **THEN** it gets `CONNECTED`

### Requirement: Entities are unavailable while Home Assistant cannot be used

When an attempt to connect has failed, and when Home Assistant has rejected the token, the driver SHALL report every entity as
unavailable, until a connection is usable again; then it SHALL report their states. A lost connection that was usable for less than 30
seconds SHALL count as a failed attempt. After a longer one, a standby or a disconnect request, the entities SHALL keep their
states while the driver makes its first attempt to connect again.

#### Scenario: Connection breaks

- **GIVEN** a Remote that is subscribed to `switch.desk_lamp`, which is off
- **WHEN** the connection to Home Assistant breaks, the next attempt fails, and a later one succeeds
- **THEN** the Remote gets the state `UNAVAILABLE` for the switch, and `OFF` once the driver is connected again

#### Scenario: Short interruption

- **GIVEN** a connection that was usable for a minute, and a Remote that is subscribed to `switch.desk_lamp`
- **WHEN** the connection breaks and the next attempt succeeds
- **THEN** the Remote gets no state `UNAVAILABLE`

### Requirement: A command waits for a connection that is being made

A command of a Remote that arrives while the driver connects after a wake-up SHALL wait until the connection is usable and then be
sent, at most for 1.5 seconds. After that, and while Home Assistant cannot be reached, it SHALL be answered with the code 503 and
SHALL NOT be sent later.

#### Scenario: The button that wakes the Remote

- **GIVEN** a driver that connects because a Remote woke up
- **WHEN** the Remote sends an entity command, and the connection is usable a moment later
- **THEN** the command is sent to Home Assistant and answered as successful

#### Scenario: Home Assistant is slow

- **GIVEN** a driver that connects because a Remote woke up
- **WHEN** the Remote sends an entity command, and the connection is usable after 3 seconds
- **THEN** the command is answered with the code 503 after 1.5 seconds, and is not sent to Home Assistant
