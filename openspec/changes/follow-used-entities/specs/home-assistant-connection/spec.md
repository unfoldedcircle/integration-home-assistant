# home-assistant-connection Specification Delta

## ADDED Requirements

### Requirement: Without the component the driver follows the entities the Remotes use

When the request for the component fails and the driver has no state subscription on the connection, it SHALL send `subscribe_entities` with `entity_ids`: the identifiers of the entities the connected
Remotes use. While a Remote is subscribed to all entities, it SHALL send it without `entity_ids`. While no Remote uses an entity, it SHALL send no subscription, and never an empty list. A failed result SHALL
close the connection with the close code 1007.

#### Scenario: Subscription

- **GIVEN** a Remote that uses `light.kitchen` and `switch.desk_lamp`
- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends `{"id": <n>, "type": "subscribe_entities", "entity_ids": ["light.kitchen", "switch.desk_lamp"]}`

#### Scenario: Remote subscribed to all entities

- **GIVEN** a Remote that subscribed to all entities
- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends `{"id": <n>, "type": "subscribe_entities"}`

#### Scenario: No entity is used

- **GIVEN** a Remote that uses no entity
- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends no `subscribe_entities` and no `subscribe_events` for `state_changed`

### Requirement: The own subscription names only identifiers of Home Assistant

A used entity can have an identifier that is not one of Home Assistant, such as `assist`, the voice assistant of the driver. The driver SHALL name in `entity_ids` only identifiers in the form of Home
Assistant, since one other identifier refuses the whole request. It SHALL NOT take one that it does not name as missing. When no used identifier is left to name, it SHALL do as when no Remote uses an
entity.

#### Scenario: Remote with the voice assistant

- **GIVEN** a Remote that uses `light.kitchen` and the voice assistant
- **WHEN** the request `unfoldedcircle/info` has failed on a new connection
- **THEN** the driver sends `{"id": <n>, "type": "subscribe_entities", "entity_ids": ["light.kitchen"]}`, and the voice assistant is not taken as removed

### Requirement: A changed set of used entities replaces the own subscription

When the used entities change on a connection without the component, the driver SHALL send `unsubscribe_events` with `subscription` set to the `id` of its `subscribe_entities` request, and then a new
`subscribe_entities` with all used entities. An event of the ended subscription SHALL be ignored. When the last used entity is gone, the driver SHALL only end the subscription.

#### Scenario: One more entity

- **GIVEN** a subscription with the `id` 4 for `light.kitchen`
- **WHEN** a Remote subscribes to `switch.desk_lamp` as well
- **THEN** the driver sends `unsubscribe_events` with `subscription` 4, and `subscribe_entities` with both entities

### Requirement: The first event of the own subscription has the states

The first event of a `subscribe_entities` request holds in `event.a` one member for each entity: its name is the entity identifier, `s` is the state and `a` are the attributes. The driver SHALL take them as the
current states of the followed entities, and a named entity that is missing as one that Home Assistant does not have. When the event has not come 60 seconds after the request, the driver SHALL end the
subscription and send it again.

#### Scenario: States of two entities

- **WHEN** Home Assistant sends `{"a": {"light.kitchen": {"s": "on", "a": {"brightness": 128}}, "switch.desk_lamp": {"s": "off", "a": {}}}}` as the first event
- **THEN** the driver has `light.kitchen` with the state `on` and the brightness 128, and `switch.desk_lamp` with the state `off`

#### Scenario: Entity that does not exist

- **GIVEN** a subscription that names `light.kitchen` and `light.removed`
- **WHEN** the first event holds `light.kitchen` only
- **THEN** the driver takes `light.removed` as removed from Home Assistant

### Requirement: A change in the short form is added to the last state

Of a later event of the subscription, the driver SHALL read `event.c`: for each entity, `+.s` is the new state, `+.a` holds the attributes that are new or have another value, and `-.a` the names of the
attributes that are gone. A state or an attribute that is not named SHALL keep its last value. A change of an entity whose state the driver does not have SHALL be ignored.

#### Scenario: Only the brightness changes

- **GIVEN** `light.kitchen` with the state `on`, the brightness 128 and the color temperature 3000
- **WHEN** Home Assistant sends `{"c": {"light.kitchen": {"+": {"a": {"brightness": 200}}}}}`
- **THEN** the driver has the state `on`, the brightness 200 and the color temperature 3000

#### Scenario: Attributes that are gone

- **GIVEN** `media_player.office` that plays, with a `media_title`
- **WHEN** Home Assistant sends `{"c": {"media_player.office": {"+": {"s": "idle"}, "-": {"a": ["media_title"]}}}}`
- **THEN** the driver has the state `idle` and no `media_title`

### Requirement: A new or a removed entity is read from the short form

An entity in `event.a` of a later event of the subscription SHALL be taken with its whole state, as in the first event: Home Assistant has it from now on. An identifier in `event.r` SHALL be taken as an
entity that was removed from Home Assistant.

#### Scenario: Entity removed

- **WHEN** Home Assistant sends `{"r": ["switch.desk_lamp"]}`
- **THEN** the driver no longer offers `switch.desk_lamp`

#### Scenario: Named entity that is added later

- **GIVEN** a subscription that names `light.hallway`, which Home Assistant did not have
- **WHEN** Home Assistant sends `{"a": {"light.hallway": {"s": "off", "a": {}}}}`
- **THEN** the driver offers `light.hallway` with the state `off`

### Requirement: The time of a change in the short form is its last update

A state in the short form carries `lc`, the time of the last change of the state, and `lu`, the time of the last update, when that is another one, both in seconds since 1970 with a fraction. Of a change, the
driver SHALL take `lu`, or `lc` without it, as the time at which it was fired, in the place of `time_fired`. The states of a first event SHALL have no such time. It SHALL read nothing else of the short form.

#### Scenario: Attribute update

- **WHEN** Home Assistant sends a change with `"+": {"lu": 1798366896.63952, "a": {"media_position": 12}}`
- **THEN** the change was fired at 2026-12-27T10:21:36.639Z

### Requirement: Home Assistant older than 2022.4 is not supported

When Home Assistant answers `subscribe_entities` with the error `unknown_command`, the driver SHALL log an error that names the version Home Assistant gave with `auth_ok` and the oldest supported one, 2022.4,
before it closes the connection.

#### Scenario: Home Assistant 2022.3

- **GIVEN** a Home Assistant server that gave the version `2022.3.8`
- **WHEN** it answers `subscribe_entities` with `unknown_command`
- **THEN** the log names `2022.3.8` and 2022.4, and the connection is closed with the close code 1007

### Requirement: The driver follows the players that can be grouped

When a Remote uses a media player that can be grouped or take over a playback, the driver SHALL send a `subscribe_entities` of its own with `entity_ids`: the media players of the same integration that no
Remote uses, at most 200, with and without the component. When these players change, it SHALL end the subscription with `unsubscribe_events` and start a new one. It SHALL NOT name these players to the
component, and SHALL NOT offer them because of the subscription.

#### Scenario: Remote with one of three players

- **GIVEN** Home Assistant with the component and the players living room, kitchen and bedroom of one integration
- **WHEN** a Remote that uses only `media_player.living_room` connects
- **THEN** the driver sends `subscribe_entities` with the kitchen and the bedroom, and the entities chosen for the Remote stay the same

#### Scenario: Without the component

- **GIVEN** Home Assistant without the component and the same three players
- **WHEN** a Remote that uses only `media_player.living_room` connects
- **THEN** the driver sends one `subscribe_entities` with the living room, and one with the kitchen and the bedroom

#### Scenario: Used player that Home Assistant gets while it starts

- **GIVEN** Home Assistant without the component, which has the three players in its entity registry and no state of them yet, and a Remote that uses only `media_player.living_room`
- **WHEN** Home Assistant gets the states of the players
- **THEN** the driver sends `subscribe_entities` with the kitchen and the bedroom

### Requirement: The states do not wait for changed display information

Without the component the driver SHALL read the display information once after each connection, and for each request of a Remote for the available entities
before it answers. The states of a connection SHALL NOT wait for it: until it is read, the one read last SHALL be used. When what was read is not what was used, the driver
SHALL send its subscription again. After a changed language of the Remote it SHALL do so with the next request, as `sensor-entity` defines.

#### Scenario: Wake-up

- **GIVEN** no component, and a driver that has read the display information on the connection before
- **WHEN** it connects again, and a Remote asks for the entity states
- **THEN** the answer does not wait for the display list

#### Scenario: Precision changed during the standby

- **GIVEN** no component, and a Remote that uses `sensor.energy_total`
- **WHEN** its display precision is changed in Home Assistant while the Remote is in standby, and the Remote wakes up
- **THEN** the Remote gets the sensor with the new option `decimals`, once the display list is read

#### Scenario: First connection

- **GIVEN** a driver that was just started
- **WHEN** it connects to Home Assistant
- **THEN** the states wait for the display information, at most 3 seconds

#### Scenario: Precision changed while the Remote is awake

- **GIVEN** no component, and a Remote that got `sensor.energy_total`
- **WHEN** its display precision is changed in Home Assistant, and the Remote asks for the available entities
- **THEN** the sensor in the answer has the new option `decimals`

## MODIFIED Requirements

### Requirement: The own subscription ends when the component is found later

When the component is found on a connection on which the driver follows entities with `subscribe_entities`
itself, the driver SHALL send `unsubscribe_events` with `subscription` set to the `id` of that
request, and SHALL then subscribe with the component.

#### Scenario: Component found after the subscription

- **GIVEN** the driver sent `subscribe_entities` for the used entities with the `id` 3
- **WHEN** a later request `unfoldedcircle/info` succeeds
- **THEN** the driver sends `unsubscribe_events` with `subscription` 3, and the subscriptions of the component

### Requirement: A state change is read from the event of a subscription

Of an event with the `id` of its state subscription with the component, the driver SHALL read `event.data.entity_id`,
`event.data.new_state.state`, `event.data.new_state.attributes` and, where present,
`event.time_fired`, and nothing else. A `new_state` of null SHALL mean that the entity was removed. An event without `new_state`,
with an entity identifier without a dot, or with an `id` that is not one of the driver SHALL be ignored.

#### Scenario: State change

- **WHEN** the component sends a `state_changed` event for `light.kitchen` with the new state `on`
- **THEN** the driver takes the state `on` and the attributes of the new state for `light.kitchen`

#### Scenario: Entity removed

- **WHEN** the component sends a `state_changed` event for `switch.desk_lamp` whose `new_state` is null
- **THEN** the driver no longer offers `switch.desk_lamp`

### Requirement: Without the component the driver asks for all states

To get all entities without the component, the driver SHALL send `get_states` with nothing but its
`id` and `type`, when a Remote asks for the available entities, and not because it has connected. Of each state in the result it SHALL read `entity_id`, `state` and
`attributes`. When Home Assistant answers with a failed result, the driver SHALL
close the connection with the close code 1007.

#### Scenario: States request

- **GIVEN** the component is not installed
- **WHEN** a Remote asks for the available entities
- **THEN** the driver sends `{"id": <n>, "type": "get_states"}`

#### Scenario: New connection

- **GIVEN** the component is not installed, and a Remote that uses `light.kitchen`
- **WHEN** the driver has connected to Home Assistant
- **THEN** the driver sends no `get_states`

### Requirement: A change to an empty state is read with the next request

A change of a followed entity to an empty state SHALL NOT be reported to a Remote. Without the component the driver SHALL then send its subscription again
when a Remote next asks for the available entities or the entity states, before it answers.

#### Scenario: Text that is cleared

- **GIVEN** no component, and a Remote that uses `sensor.doorbell_message` with the value `Parcel`
- **WHEN** its state becomes empty in Home Assistant, and the Remote then asks for the entity states
- **THEN** the Remote gets no change before its request, and the answer has an empty text as value

## REMOVED Requirements

### Requirement: Without the component the driver subscribes to all state changes

**Reason**: Every state change of the installation reached the driver, with the whole old and new state.
**Migration**: "Without the component the driver follows the entities the Remotes use".

### Requirement: With the component the driver follows the players that can be grouped

**Reason**: Without the component the states of all entities were reported, and the players needed no subscription. That is no longer so.
**Migration**: "The driver follows the players that can be grouped".

### Requirement: The states are read again when the display information has changed

**Reason**: The states of a connection no longer wait for the display information, and a request for the available entities reads all states each time.
**Migration**: "The states do not wait for changed display information".
