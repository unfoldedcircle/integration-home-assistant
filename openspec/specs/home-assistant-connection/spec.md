# home-assistant-connection Specification

## Purpose

The driver is a client of the Home Assistant WebSocket API. This capability defines what the
driver sends to Home Assistant and what it expects from it, message by message: the transport,
the authentication, the identifiers of requests, each request the driver makes, the events it
reads, and the messages of the Unfolded Circle component for Home Assistant (the Home Assistant
component). When the driver connects, reconnects and gives up, and what a Remote sees of it, is
defined by `connection-lifecycle`; which entities are offered by `entity-catalog`; the content of
a service call, of a voice session and of media browsing by the capabilities of these.

## Requirements

### Requirement: The driver talks to Home Assistant over one WebSocket connection

The driver SHALL open one WebSocket connection to the address in effect, as
`driver-configuration` defines it: without TLS for the scheme `ws`, with TLS for `wss`. Every API
message the driver sends SHALL be one JSON object in a text message. The driver SHALL send binary
messages only for the audio of a voice session.

#### Scenario: Address without TLS

- **GIVEN** the address `ws://ha.example.com:8123/api/websocket`
- **WHEN** the driver connects
- **THEN** it opens a WebSocket connection to that host, port and path without TLS

#### Scenario: Address with TLS

- **GIVEN** the address `wss://ha.example.com/api/websocket`
- **WHEN** the driver connects
- **THEN** it opens a WebSocket connection with TLS to port 443

### Requirement: The certificate of the server is validated unless that is switched off

For an address with `wss`, the driver SHALL validate the certificate of the server and its host
name against the certificate authorities the system of its host trusts, and SHALL NOT connect
when the validation fails. It SHALL accept any certificate and host name when the setting
`disable_cert_validation` is true, or when the environment variable
`UC_DISABLE_CERT_VERIFICATION` is `true` or `1`.

#### Scenario: Self-signed certificate

- **GIVEN** a Home Assistant server with a self-signed certificate and the default settings
- **WHEN** the driver connects to its `wss` address
- **THEN** no connection is established

#### Scenario: Validation switched off in the setup

- **GIVEN** the same server, and `disable_cert_validation` set in the expert settings of the setup
- **WHEN** the driver connects
- **THEN** the connection is established

### Requirement: A message is limited to the configured maximum frame size

The driver SHALL accept a message of Home Assistant up to the configured `max_frame_size_kb`, in
units of 1024 bytes, whether it arrives in one frame or in several. It SHALL end the connection
when a frame, or a message of several frames, is larger. What follows is defined by
`connection-lifecycle`.

#### Scenario: Message in two frames within the limit

- **GIVEN** a maximum frame size of 1 kilobyte
- **WHEN** Home Assistant sends a message of 1000 bytes in two frames
- **THEN** the driver reads the message and the connection stays

#### Scenario: Message above the limit

- **GIVEN** a maximum frame size of 1 kilobyte
- **WHEN** Home Assistant sends a message of 1400 bytes in two frames of 700 bytes
- **THEN** the driver ends the connection

### Requirement: The driver authenticates with the access token

When Home Assistant sends `auth_required`, the driver SHALL answer with a message of the type
`auth` that holds the access token in effect in `access_token`, and no identifier. It SHALL
make its requests only after Home Assistant has answered `auth_ok`.

#### Scenario: Authentication

- **WHEN** Home Assistant sends `{"type": "auth_required"}` on a new connection
- **THEN** the driver sends `{"type": "auth", "access_token": "<token>"}`

### Requirement: A rejected token is not tried again

When Home Assistant answers `auth_invalid`, the driver SHALL send no further message, SHALL close
the connection with the close code 1000, and SHALL NOT connect again with that token by itself.
What a Remote sees of it is defined by `connection-lifecycle`.

#### Scenario: Token revoked in Home Assistant

- **GIVEN** an access token that Home Assistant no longer accepts
- **WHEN** the driver connects and sends it
- **THEN** Home Assistant gets the token once, and no second connection follows

### Requirement: Requests are numbered from 1 on each connection

Every request the driver sends after `auth_ok` SHALL have an `id`, a whole number. The first
request of a connection SHALL have the identifier 1 and every further one a higher number than
the request sent before it. After a new connection the numbering SHALL start at 1 again, and
nothing of the connection before SHALL be expected any more: no answer, no subscription and no
event.

#### Scenario: First request

- **WHEN** Home Assistant has sent `auth_ok`
- **THEN** the first request of the driver has the `id` 1

#### Scenario: New connection

- **GIVEN** a connection on which the driver sent 40 requests was lost
- **WHEN** the driver has authenticated on a new connection
- **THEN** its first request has the `id` 1 again

### Requirement: An answer is matched by its identifier

The driver SHALL take a message of the type `result` as the answer to the request with the same
`id`, and `success` in it as the outcome; a `result` without `success` SHALL count as failed. A
`result` for an identifier the driver does not wait for SHALL be ignored, and so SHALL a message
of a type the driver does not know.

#### Scenario: Result nobody waits for

- **WHEN** Home Assistant sends a `result` with an `id` the driver sent no request with
- **THEN** the driver ignores it and the connection stays

#### Scenario: Unknown message type

- **WHEN** Home Assistant sends a message of a type the driver does not know
- **THEN** the driver ignores it and the connection stays

### Requirement: A message the driver cannot read ends the connection

When a text message of Home Assistant is not a JSON object, the driver SHALL close the connection
with the close code 1007. When Home Assistant sends a binary message, the driver SHALL close it
with the close code 1003.

#### Scenario: Text that is not JSON

- **WHEN** Home Assistant sends the text `no json`
- **THEN** the driver closes the connection with the close code 1007

### Requirement: A connection the driver ends on purpose is closed normally

When the driver ends the connection because it shall be disconnected, it SHALL send a close frame
with the close code 1000. When it ends the connection because its `ping` messages were not
answered, it SHALL send the close code 1000 with the reason `heartbeat timeout`.

#### Scenario: Disconnect

- **GIVEN** a connected driver
- **WHEN** a Remote asks the driver to disconnect
- **THEN** Home Assistant gets a close frame with the close code 1000

### Requirement: The driver asks for the Home Assistant component after the authentication

After `auth_ok` the driver SHALL send a request of the type `unfoldedcircle/info`, with nothing
but its `id` and `type`. A successful result SHALL mean that the Home Assistant component is
installed; a failed result that it is not. Of the result the driver SHALL read `success` only.
The component SHALL be asked for anew on each connection.

#### Scenario: Component installed

- **WHEN** Home Assistant answers the request `unfoldedcircle/info` with `success` true
- **THEN** the driver uses the messages of the component on this connection

#### Scenario: Component not installed

- **WHEN** Home Assistant answers the request with `success` false and the error `unknown_command`
- **THEN** the driver subscribes to the state changes of Home Assistant itself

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

### Requirement: Without the component the driver subscribes to all state changes

When the request for the component fails and the driver has no state subscription on the
connection, it SHALL send `subscribe_events` with `event_type` `state_changed`. It SHALL take the
events that carry the `id` of that request as state changes. When Home Assistant answers the subscription with a failed result, the
driver SHALL close the connection with the close code 1007.

#### Scenario: Subscription

- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends `{"id": <n>, "type": "subscribe_events", "event_type": "state_changed"}`

### Requirement: The own subscription ends when the component is found later

When the component is found on a connection on which the driver subscribed to `state_changed`
itself, the driver SHALL send `unsubscribe_events` with `subscription` set to the `id` of its
`subscribe_events` request, and SHALL then subscribe with the component.

#### Scenario: Component found after the subscription

- **GIVEN** the driver subscribed to `state_changed` with the `id` 3
- **WHEN** a later request `unfoldedcircle/info` succeeds
- **THEN** the driver sends `unsubscribe_events` with `subscription` 3, and the subscriptions of the component

### Requirement: A state change is read from the event of a subscription

Of an event with the `id` of its state subscription, the driver SHALL read `event.data.entity_id`,
`event.data.new_state.state`, `event.data.new_state.attributes` and, where present,
`event.time_fired`, and nothing else. A `new_state` of null SHALL mean that the entity was removed. An event without `new_state`,
with an entity identifier without a dot, or with an `id` that is not one of the driver SHALL be ignored.

#### Scenario: State change

- **WHEN** Home Assistant sends a `state_changed` event for `light.kitchen` with the new state `on`
- **THEN** the driver takes the state `on` and the attributes of the new state for `light.kitchen`

#### Scenario: Entity removed

- **WHEN** Home Assistant sends a `state_changed` event for `switch.desk_lamp` whose `new_state` is null
- **THEN** the driver no longer offers `switch.desk_lamp`

### Requirement: Without the component the driver asks for all states

To get entities without the component, the driver SHALL send `get_states` with nothing but its
`id` and `type`, as soon as the connection can be used. Of each state in the result it SHALL read `entity_id`, `state` and
`attributes`. When there is no answer within 60 seconds, it SHALL ask again. When Home Assistant answers with a failed result, the driver SHALL
close the connection with the close code 1007.

#### Scenario: States request

- **GIVEN** the component is not installed
- **WHEN** the driver has connected to Home Assistant
- **THEN** the driver sends `{"id": <n>, "type": "get_states"}`

### Requirement: With the component the driver subscribes to the entities of the Remote

When the component is found, the driver SHALL send `unfoldedcircle/event/entities/subscribe` with
`data.entities`, the list of the subscribed entity identifiers, and `data.client_id`, the name of
the Remote. It SHALL take the events with the `id` of that request as state changes, in the form
of the requirement on state changes.

#### Scenario: Subscription with two entities

- **GIVEN** the Remote `remote-kitchen` subscribed to `light.kitchen` and `switch.desk_lamp`
- **WHEN** the component is found
- **THEN** the driver sends `unfoldedcircle/event/entities/subscribe` with these two entities in `data.entities` and `remote-kitchen` in `data.client_id`

#### Scenario: Event of the component

- **WHEN** the component sends an event with the `id` of that request, with `event.data.entity_id` `light.kitchen` and a `new_state`
- **THEN** the driver takes it as a state change of `light.kitchen`

### Requirement: A changed subscription replaces the one before

When the subscribed entities change on a connection with the component, the driver SHALL first
send `unfoldedcircle/event/entities/unsubscribe` with `data.subscription_id`, the `id` of its
subscription request, and `data.client_id`, and then a new
`unfoldedcircle/event/entities/subscribe` with the whole list of subscribed entities.

#### Scenario: One more entity

- **GIVEN** a subscription with the `id` 4 for `light.kitchen`
- **WHEN** a Remote subscribes to `switch.desk_lamp` as well
- **THEN** the driver sends the unsubscription with `subscription_id` 4, and a new subscription with both entities

### Requirement: With the component the driver subscribes to the entities configured in Home Assistant

When the component is found, the driver SHALL send `unfoldedcircle/event/configure/subscribe`
with `data.client_id`, the name of the Remote, and `data.version`, the version of the driver. An
event with the `id` of that request carries in `event.data` a list of states in the form of a
`get_states` result: the list of entities `entity-catalog` defines.

#### Scenario: Entities chosen in Home Assistant

- **WHEN** the component sends an event with the `id` of that request and the states of `light.kitchen` and `switch.desk_lamp` in `event.data`
- **THEN** the driver takes these two entities as the list of entities sent by the component

### Requirement: The configuration subscription is renewed for a name and with each subscription change

On a connection with the component, the driver SHALL send
`unfoldedcircle/event/configure/unsubscribe` with `data.subscription_id` and `data.client_id`,
and then a new `unfoldedcircle/event/configure/subscribe`, each time a Remote tells the driver
its name, and each time the subscribed entities change.

#### Scenario: Name of the Remote arrives after the connection

- **GIVEN** a connection with the component on which the driver subscribed with an empty `client_id`
- **WHEN** the Remote tells the driver its host name `remote-kitchen`
- **THEN** the driver ends the configuration subscription and subscribes again with `client_id` `remote-kitchen`

### Requirement: With the component the driver asks the component for states

To get entities with the component, the driver SHALL send `unfoldedcircle/entities/states` with
`data.entity_ids`, a list of entity identifiers, and `data.client_id`, the name of the Remote,
and SHALL read the result as that of `get_states`. Which identifiers the list holds is defined by
`entity-catalog`. A failed result SHALL close the connection with the close code 1007.

#### Scenario: States of the subscribed entities

- **GIVEN** the component is found and the Remote `remote-kitchen` subscribed to `light.kitchen`
- **WHEN** the Remote asks for the entity states
- **THEN** the driver sends `unfoldedcircle/entities/states` with `["light.kitchen"]` in `data.entity_ids` and `remote-kitchen` in `data.client_id`

### Requirement: The name of the Remote is sent as client_id

In every message of the component that has `data.client_id`, the driver SHALL send the name of
the Remote that `entity-catalog` defines, and an empty text while it has none.

#### Scenario: No name yet

- **GIVEN** the component is found before a Remote has told its host name
- **WHEN** the driver subscribes with the component
- **THEN** `data.client_id` is an empty text

### Requirement: A command is sent as a service call that is not waited for

For a command to an entity, the driver SHALL send `call_service` with `domain`, the domain of the
entity identifier, `service`, `target.entity_id`, the entity identifier, and `service_data` as the
capability of the entity type defines it; without service data the member SHALL be left out. The
driver SHALL answer the command without waiting for the result. For groups and the playback transfer,
`media-player-entity` defines the entity, the domain and the order of the calls.

#### Scenario: Service call without data

- **WHEN** a Remote switches `input_boolean.guest_mode` on
- **THEN** the driver sends `call_service` with the domain `input_boolean`, the service `turn_on`, the target entity `input_boolean.guest_mode` and no `service_data`

#### Scenario: Service that fails in Home Assistant

- **WHEN** Home Assistant answers a `call_service` with `success` false
- **THEN** the command keeps its answer, and the driver sends nothing to the Remote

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

### Requirement: The driver reads how sensors are displayed

After `auth_ok`, each time before it asks for entity states, and when the language of the Remote
changes on an authenticated connection, the driver SHALL send
`config/entity_registry/list_for_display` and, after a successful result, `frontend/get_translations`
with `category` and `language`: the language of the Remote in the form of Home Assistant, `en`
until it is known. What it reads from the answers is defined by `sensor-entity`.

#### Scenario: Translations of the sensor device classes

- **GIVEN** a Remote set to German
- **WHEN** the driver has authenticated and Home Assistant has answered the display list
- **THEN** the driver sends `frontend/get_translations` with the language `de`, the category `entity_component` and the integration `sensor`

### Requirement: Requests for sensor display are best effort

The driver SHALL wait 3 seconds in all for the answers to `config/entity_registry/list_for_display` and
`frontend/get_translations`. A failed result, or no answer in that time, SHALL NOT end the
connection and SHALL NOT keep the driver from asking for entity states.

#### Scenario: Home Assistant without the display list

- **WHEN** Home Assistant answers `config/entity_registry/list_for_display` with `success` false
- **THEN** the driver goes on and asks for the entity states

#### Scenario: Display list without an answer

- **GIVEN** Home Assistant does not answer `config/entity_registry/list_for_display`
- **WHEN** a Remote asks for the available entities for the first time
- **THEN** the Remote gets the entities within 5 seconds, without decimal places and translations

### Requirement: Voice uses the Assist pipeline requests and binary audio

The driver SHALL ask for the Assist pipelines with `assist_pipeline/pipeline/list` and start a
voice session with `assist_pipeline/run`, waiting 5 seconds for each result. Events with the `id`
of a run request SHALL be the events of that session. Audio SHALL be sent as binary messages
whose first byte is the `runner_data.stt_binary_handler_id` of the `run-start` event of the
session. The rest is defined by `voice-assist`.

#### Scenario: Audio of a session

- **GIVEN** a `run-start` event with the handler identifier 1
- **WHEN** the Remote sends audio for that session
- **THEN** the driver sends binary messages that start with the byte 1, followed by the audio

### Requirement: Media is browsed and searched with the requests of the media player

The driver SHALL browse media with `media_player/browse_media`, and search with
`media_player/search_media` or, for a media source, `media_source/search_media`. It SHALL wait
10 seconds for the answer. The content of these requests and answers is defined by
`media-browsing`.

#### Scenario: No answer

- **WHEN** Home Assistant does not answer a `media_player/browse_media` request within 10 seconds
- **THEN** the driver stops waiting, and the connection stays

### Requirement: Message tracing does not show the access token

When the environment variable `UC_HASS_MSG_TRACING` is `in`, `out` or `all`, the driver SHALL
write the received, the sent, or all text messages of the Home Assistant connection to its log
at the level debug. A sent message that holds `access_token` SHALL be logged with its type only,
and a sent binary message with its size only.

#### Scenario: Tracing of the authentication

- **GIVEN** `UC_HASS_MSG_TRACING` is `all` and the log level is debug
- **WHEN** the driver authenticates
- **THEN** the log shows that an `auth` message was sent, without the access token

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

### Requirement: A change to an empty state is read with the next request

An event of the state subscription with an empty state SHALL NOT be reported to a Remote. Without the component the driver SHALL then ask for all
states again when a Remote next asks for the available entities or the entity states, before it answers.

#### Scenario: Text that is cleared

- **GIVEN** no component, and a Remote that uses `sensor.doorbell_message` with the value `Parcel`
- **WHEN** its state becomes empty in Home Assistant, and the Remote then asks for the entity states
- **THEN** the Remote gets no change before its request, and the answer has an empty text as value

### Requirement: The states are read again when the display information has changed

Without the component the driver SHALL read the display information for each request of a Remote for the available entities or the entity
states. It SHALL ask for all states again, before it answers, only when the display information is not the one of the last time.

#### Scenario: Nothing has changed

- **GIVEN** no component, and a Remote that got the available entities
- **WHEN** it asks for them again
- **THEN** Home Assistant gets a request for the display list, and none for the states

#### Scenario: Precision changed

- **GIVEN** no component, and a Remote that got `sensor.energy_total`
- **WHEN** its display precision is changed in Home Assistant, and the Remote asks for the available entities
- **THEN** Home Assistant gets a request for the states, and the sensor has the new option `decimals`

### Requirement: The integration of the media players is read from the entity registry

From the answer to `config/entity_registry/list_for_display` the driver SHALL read the integration of each media player, and whether it is hidden. Without that list the media players SHALL have no candidates, no group volume and no
transfer.

#### Scenario: Home Assistant without the list

- **WHEN** Home Assistant answers the request with an error
- **THEN** a player with grouping has its members, an empty list of candidates, and not the features `group_volume` and `transfer_playback`

### Requirement: With the component the driver follows the players that can be grouped

When the states come from the component and a Remote uses a media player that can be grouped or take over a playback, the driver SHALL send `subscribe_entities` with `entity_ids`: the media players of the same integration that no Remote uses, at most 200. When these players change, it SHALL end the
subscription with `unsubscribe_events` and start a new one. It SHALL NOT name these players to the component, and SHALL NOT offer them because of the subscription.

#### Scenario: Remote with one of three players

- **GIVEN** Home Assistant with the component and the players living room, kitchen and bedroom of one integration
- **WHEN** a Remote that uses only `media_player.living_room` connects
- **THEN** the driver sends `subscribe_entities` with the kitchen and the bedroom, and the entities chosen for the Remote stay the same

#### Scenario: Without the component

- **WHEN** the driver is connected to a Home Assistant without the component
- **THEN** it sends no `subscribe_entities`

### Requirement: The states of followed players are read in their short form

Of the events of `subscribe_entities` the driver SHALL read the states in `a`, the changes in `c` with the new and the removed attributes, and the removed entities in `r`. A failed subscription SHALL be logged as a warning and SHALL NOT end the connection.

#### Scenario: Volume of a player that is not used

- **GIVEN** a group of the living room, which the Remote uses, and the kitchen, which it does not
- **WHEN** Home Assistant sends a change with a higher `volume_level` for the kitchen
- **THEN** the Remote gets the new `group_volume` for `media_player.living_room`

#### Scenario: Subscription that is refused

- **WHEN** Home Assistant answers `subscribe_entities` with `success` false
- **THEN** the connection stays, and the groups are reported with the players that are known
