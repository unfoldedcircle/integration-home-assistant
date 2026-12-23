# Spec Delta

## ADDED Requirements

### Requirement: The driver follows the loading of components while the component is not found

When the request for the component fails, the driver SHALL send `subscribe_events` with `event_type`
`component_loaded`, once on a connection. An event with the `id` of that request whose
`event.data.component` is `unfoldedcircle` SHALL count as the report that the component is loaded; other
events of it SHALL be ignored. When the component is found, the driver SHALL send `unsubscribe_events`
with the `id` of that request. A failed result of the subscription SHALL NOT end the connection.

#### Scenario: Subscription after the first failed request

- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends `{"id": <n>, "type": "subscribe_events", "event_type": "component_loaded"}`

#### Scenario: Another component is loaded

- **GIVEN** the driver subscribed to `component_loaded`
- **WHEN** Home Assistant sends an event of that subscription with `event.data.component` `zeroconf`
- **THEN** the driver sends nothing

#### Scenario: Component found

- **GIVEN** the driver subscribed to `component_loaded` with the `id` 3
- **WHEN** a later request `unfoldedcircle/info` succeeds
- **THEN** the driver sends `unsubscribe_events` with `subscription` 3

### Requirement: A service call that could not be sent in time is dropped

While Home Assistant does not take messages, the driver SHALL keep what it has to send in its order,
at most 256 messages. A `call_service` that has waited 5 seconds SHALL NOT be sent any more, and the
driver SHALL log a warning. Other messages SHALL NOT be dropped for their age, and the connection
SHALL NOT end because of a dropped call. A message the operating system has taken for sending counts
as sent.

#### Scenario: Home Assistant does not read for a while

- **GIVEN** a connection on which Home Assistant takes no data, and a volume command that waits to be sent
- **WHEN** Home Assistant takes data again after 8 seconds
- **THEN** the volume command is not sent, and a command given after that is

#### Scenario: The driver closes the connection while a command waits

- **GIVEN** a `call_service` that has waited less than 5 seconds
- **WHEN** the driver closes the connection
- **THEN** the driver sends the command before the close frame, for at most 5 seconds more

## MODIFIED Requirements

### Requirement: A component that becomes available later is found

While the component is not found on a connection, the driver SHALL send `unfoldedcircle/info` again:
each time before it asks Home Assistant for entity states, when Home Assistant reports that the component
is loaded, and 5, 10, 20, 40, 80, 160 and 320 seconds after the request before it, counted from the first
one. After that it SHALL NOT repeat the request by itself. Once the component is found on a connection,
the driver SHALL NOT ask again on that connection.

#### Scenario: Component that starts after the connection

- **GIVEN** a connection made while Home Assistant was starting, on which the first request failed
- **WHEN** the component answers a later request `unfoldedcircle/info` with `success` true
- **THEN** the driver uses the messages of the component from then on, and stops asking

#### Scenario: Component loaded while the driver is connected

- **GIVEN** a connection without the component, 20 minutes old
- **WHEN** Home Assistant sends the event `component_loaded` with the component `unfoldedcircle`
- **THEN** the driver sends the request `unfoldedcircle/info` at once

#### Scenario: Installation without the component

- **GIVEN** a Home Assistant server without the component, and no request for entity states
- **WHEN** the driver stays connected for an hour
- **THEN** it has sent the request `unfoldedcircle/info` 8 times, the last time about 11 minutes after the authentication

### Requirement: The heartbeat is an API ping or a WebSocket ping frame

Without the setting `ping_frames`, the heartbeat of the driver SHALL be a message of the type
`ping` with an `id`, and any message of the type `pong` SHALL count as its answer. It SHALL send no
`ping` before Home Assistant has answered `auth_ok`. With
`ping_frames`, the driver SHALL send WebSocket ping frames instead and no `ping` messages. When a
heartbeat is sent and when it counts as failed is defined by `connection-lifecycle`.

#### Scenario: API ping

- **GIVEN** the default heartbeat settings
- **WHEN** a heartbeat is due
- **THEN** the driver sends `{"id": <n>, "type": "ping"}`

#### Scenario: Ping frames

- **GIVEN** `ping_frames` is set
- **WHEN** heartbeats are due
- **THEN** the driver sends WebSocket ping frames and no message of the type `ping`

#### Scenario: Heartbeat due before the authentication

- **GIVEN** a new connection on which Home Assistant has not answered `auth_ok` yet
- **WHEN** a heartbeat is due
- **THEN** the driver sends no message of the type `ping`
