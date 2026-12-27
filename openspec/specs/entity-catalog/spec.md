# entity-catalog Specification

## Purpose

The entities of the driver are those of a Home Assistant server. The driver keeps them, and Home
Assistant reports what changes. This capability defines which Home Assistant entities the driver
offers to a Remote, how they are identified and named, how the available entities and the entity
states are produced when a Remote asks, which entities the driver follows, and to whom a change is
reported. Where the Unfolded Circle component for Home Assistant (the Home Assistant component) is
installed, it decides which entities a Remote is offered. The entity types are defined by their own
capabilities, the messages to Home Assistant by `home-assistant-connection`.

## Requirements

### Requirement: Entities of the supported Home Assistant domains are offered

The domain of a Home Assistant entity is the part of its entity identifier before the first dot.
The driver SHALL offer an entity of the domains `button`, `switch`, `climate`, `cover`, `light`,
`media_player`, `remote`, `sensor`, `select` and `number` to a Remote as an entity of the type of
the same name.

#### Scenario: Light

- **GIVEN** Home Assistant has the entity `light.kitchen`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds an entity of the type light for it

### Requirement: Entities of some other domains are offered as an existing entity type

The driver SHALL offer an entity of the domain `input_boolean` as a switch, of `binary_sensor` as
a sensor, of `input_button`, `script` and `scene` as a button, of `input_select` as a select, and
of `input_number` and `counter` as a number.

#### Scenario: Scene

- **GIVEN** Home Assistant has the entity `scene.movie_night`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds an entity of the type button for it

#### Scenario: Input boolean

- **GIVEN** Home Assistant has the entity `input_boolean.guest_mode`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds an entity of the type switch for it

### Requirement: Entities of other domains are not offered

The driver SHALL NOT offer an entity of any other domain, and SHALL NOT report its changes to a
Remote.

#### Scenario: Unsupported domain

- **GIVEN** Home Assistant has the entities `vacuum.robot` and `switch.desk_lamp`
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds `switch.desk_lamp` and nothing for `vacuum.robot`

### Requirement: The entity identifier is the Home Assistant entity identifier

The identifier of an offered entity SHALL be the entity identifier of Home Assistant, unchanged
and with its domain, also for a domain that is offered as another entity type. An update of the
driver SHALL NOT change the identifier of an entity: the configuration of a Remote refers to an
entity by it.

#### Scenario: Entity of a mapped domain

- **GIVEN** Home Assistant has the entity `input_boolean.guest_mode`
- **WHEN** a Remote asks for the available entities
- **THEN** the switch offered for it has the identifier `input_boolean.guest_mode`

#### Scenario: Update of the driver

- **GIVEN** a Remote that uses the entity `light.kitchen` in an activity
- **WHEN** the driver is updated
- **THEN** the driver offers and reports that entity as `light.kitchen`, and the activity works as before

### Requirement: The name of an entity is its friendly name in Home Assistant

The name of an offered entity SHALL be the value of its attribute `friendly_name` in Home
Assistant, given as the English name only. An entity without that attribute SHALL have its entity
identifier as name.

#### Scenario: Friendly name

- **GIVEN** `light.kitchen` has the friendly name "Küche Decke"
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has the one name "Küche Decke", for the language `en`

#### Scenario: No friendly name

- **GIVEN** `switch.desk_lamp` has no friendly name
- **WHEN** a Remote asks for the available entities
- **THEN** the name of the entity is `switch.desk_lamp`

### Requirement: An offered entity carries what its entity type defines, and no area or device

An offered entity SHALL have its identifier, its entity type and its name, and the features, the device class and the options that
the capability of its entity type defines. Its attributes SHALL be given with the entity states and the changes, and not with the
available entities. It SHALL have no area and SHALL belong to no device.

#### Scenario: Entity in an area of Home Assistant

- **GIVEN** `light.kitchen` is assigned to the area "Kitchen" in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the entity has no area

### Requirement: An entity that cannot be converted is left out

An entity of a supported domain that Home Assistant returns without attributes, or with a state
its entity type does not accept, SHALL be left out of the answer. The other entities SHALL be
offered.

#### Scenario: One entity cannot be converted

- **GIVEN** Home Assistant returns `switch.desk_lamp` with the state `on` and `switch.broken` with a state that is neither on nor off, unavailable or unknown
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds `switch.desk_lamp` and not `switch.broken`

### Requirement: An entity that is unavailable in Home Assistant is offered

The driver SHALL offer an entity of a supported domain also while its state in Home Assistant is
`unavailable` or `unknown`. How that state is shown is defined by the capability of its entity
type.

#### Scenario: Unavailable light

- **GIVEN** `light.kitchen` has the state `unavailable` in Home Assistant
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds `light.kitchen`

### Requirement: Home Assistant Assist is offered as one voice assistant entity

When Home Assistant has at least one Assist pipeline with a speech-to-text engine, the driver
SHALL offer one more entity, of the type voice assistant and with the identifier `assist`.
Without such a pipeline it SHALL offer none.
The driver SHALL ask Home Assistant for the pipelines each time a Remote asks for the available
entities or the entity states. The entity is defined by `voice-assist`.

#### Scenario: Assist is set up

- **GIVEN** Home Assistant has two Assist pipelines
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds exactly one entity of the type voice assistant, with the identifier `assist`

#### Scenario: No pipeline

- **GIVEN** Home Assistant has no Assist pipeline
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds no voice assistant entity

### Requirement: The Home Assistant component decides which entities a Remote is offered

With the Home Assistant component, the driver SHALL NOT ask for all entities. It SHALL ask the
component for the entities of the Remote, as "A request to the component names the entities of all Remotes" defines, and
SHALL offer the entities the component returns, by the rules of this capability.

#### Scenario: Entities chosen in Home Assistant

- **GIVEN** the component is installed and returns `light.kitchen` and `switch.desk_lamp` for the Remote
- **WHEN** the Remote asks for the available entities
- **THEN** the answer holds these two entities, and the voice assistant entity if Assist is set up

### Requirement: A list of entities sent by the Home Assistant component is given once

When the component sends a list of entities, the driver SHALL offer them at once, next to those it offers already, and SHALL answer the
next request for the available entities without asking the component. The request after that SHALL be answered as every
other.

#### Scenario: Entities configured in Home Assistant

- **GIVEN** the user chose `light.kitchen` for the Remote in Home Assistant, and the component sent it to the driver
- **WHEN** the Remote asks for the available entities twice
- **THEN** the first answer holds `light.kitchen` as the component sent it, and the second is read from Home Assistant

### Requirement: The driver keeps the subscribed entities of each Remote

The driver SHALL keep, for each connected Remote, the entity identifiers the Remote subscribed
to: a subscription adds identifiers, an unsubscription removes them, and they end with the
connection of the Remote. A configured driver SHALL accept both also while it is not connected to
Home Assistant.

#### Scenario: Subscription while Home Assistant is not connected

- **GIVEN** a configured driver that is not connected to Home Assistant
- **WHEN** a Remote subscribes to `light.kitchen`
- **THEN** the subscription is confirmed, and it is in effect once the driver is connected

### Requirement: With the Home Assistant component only the subscribed entities are followed

With the Home Assistant component, the driver SHALL tell the component the subscribed entities
and the name of the Remote when it has connected to Home Assistant and each time a Remote
subscribes or unsubscribes, and SHALL receive from the component the changes of these entities
only.

#### Scenario: Another entity is subscribed

- **GIVEN** the component is installed and a Remote is subscribed to `light.kitchen`
- **WHEN** the Remote subscribes to `switch.desk_lamp` as well
- **THEN** the driver tells the component both entities for this Remote

### Requirement: Without the Home Assistant component all entities are followed

Without the Home Assistant component, the driver SHALL follow the state changes of all entities of
Home Assistant, whatever a Remote subscribed to.

#### Scenario: No subscription

- **GIVEN** no component, and no Remote subscribed to `switch.desk_lamp`
- **WHEN** `switch.desk_lamp` is switched on in Home Assistant
- **THEN** the driver receives the change

### Requirement: A change is reported to the Remotes that are awake

A change the driver receives for an entity of a supported domain SHALL be reported to every
connected Remote that subscribed to the entity and is not in standby, with the attributes that changed. A change SHALL NOT be sent
to a Remote in standby; what it missed SHALL be sent after its wake-up. The capability of an entity type defines which attributes it has.

#### Scenario: Subscribed Remote

- **GIVEN** a Remote that is awake and subscribed to `light.kitchen`
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** the Remote gets the change

#### Scenario: Two Remotes

- **GIVEN** two connected Remotes that are awake and subscribed to `light.kitchen`
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** both Remotes get the change

#### Scenario: Remote in standby

- **GIVEN** a Remote in standby that subscribed to `light.kitchen`, and a driver that stays connected to Home Assistant because of another Remote
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** nothing is sent to the Remote while it is in standby

#### Scenario: Nothing a Remote sees has changed

- **WHEN** Home Assistant reports a change of an attribute that the entity does not have on a Remote
- **THEN** the Remote gets no change

### Requirement: A Remote is named by its host name

When a Remote connects, the driver SHALL ask it for its version information and SHALL use the
host name in the answer as the name of the Remote towards the Home Assistant component. Until a
Remote has answered, the name SHALL be empty, and the first request for states to the component SHALL wait for it for up to one second.

#### Scenario: Remote connects

- **GIVEN** the component is installed
- **WHEN** a Remote with the host name `remote-kitchen` connects and subscribes to `light.kitchen`
- **THEN** the driver tells the component the entity `light.kitchen` for `remote-kitchen`

#### Scenario: First request

- **GIVEN** the component is installed, and a driver that was just started
- **WHEN** a Remote with the host name `remote-kitchen` connects
- **THEN** the first request for states has the name `remote-kitchen`

### Requirement: Without a connection to Home Assistant, entity requests are answered as unavailable

While the driver has loaded no entities since its start, it SHALL answer a request for the available entities or the
entity states with the code 503 and a code that names the reason, and SHALL NOT answer with an empty list. While it
connects or loads the entities, the answer SHALL wait for them, at most 5 seconds. After a failed attempt to connect, and
until the driver is connected again, the answer SHALL NOT wait.

#### Scenario: Home Assistant cannot be reached

- **GIVEN** a configured driver that was just started and whose Home Assistant server refuses connections
- **WHEN** a Remote asks for the available entities after an attempt has failed
- **THEN** the answer has the code 503 and the reason `DEVICE_UNREACHABLE`

#### Scenario: Next attempt after a failed one

- **GIVEN** a driver that was just started and whose first attempt to connect has failed
- **WHEN** a Remote asks for the available entities while the driver makes the next attempt
- **THEN** the answer comes at once, with the code 503 and the reason `DEVICE_UNREACHABLE`

#### Scenario: Rejected token

- **GIVEN** a driver that was just started and whose token Home Assistant has rejected
- **WHEN** a Remote asks for the available entities
- **THEN** the answer has the code 503 and the reason `DEVICE_UNAUTHORIZED`

#### Scenario: Home Assistant is slow

- **GIVEN** a configured driver that was just started and whose Home Assistant server accepts the connection and does not answer
- **WHEN** a Remote asks for the available entities
- **THEN** the answer comes after 5 seconds, with the code 503 and the reason `ENTITIES_LOADING`

#### Scenario: Home Assistant has no entities

- **GIVEN** a Home Assistant server without an entity the driver offers
- **WHEN** a Remote asks for the available entities, and the driver has read them
- **THEN** the answer is an empty list

### Requirement: The driver keeps the entities of Home Assistant

After each connection to Home Assistant the driver SHALL read the states once and offer the entities they hold, by the rules of this
capability; an entity it offered before that is not among them SHALL no longer be offered. While it is connected it SHALL keep them
current with the changes Home Assistant reports. An entity that has not changed SHALL cause no message to a Remote, whatever the
number of entities. With the Home Assistant component, this holds for the entities a Remote uses.

#### Scenario: Two requests of a Remote

- **GIVEN** no component, and a Remote that got the available entities
- **WHEN** it asks for them again
- **THEN** it gets the current ones, and Home Assistant gets no further request for states

#### Scenario: Home Assistant is connected again and nothing has changed

- **GIVEN** no component, a Remote that is awake, and a connection to Home Assistant that breaks
- **WHEN** the driver is connected again
- **THEN** the Remote gets no message about an entity it does not use

### Requirement: The entity states are current after a wake-up

When a Remote asks for the entity states or the available entities while the driver connects to Home Assistant or reads the states, the
answer SHALL wait until they are read, at most 5 seconds. After that time it SHALL hold what the driver has, and the
changes SHALL follow when they are known. After a failed attempt to connect, and until the driver is connected again, the answer
SHALL NOT wait.

#### Scenario: Changed during the standby

- **GIVEN** a Remote that uses `switch.desk_lamp`, which was off when the Remote entered standby
- **WHEN** the switch is switched on in Home Assistant, and the Remote wakes up and asks for the entity states
- **THEN** the answer holds the switch with the state `ON`

#### Scenario: Next attempt after a failed one

- **GIVEN** a Remote that uses `switch.desk_lamp`, which is off, and a driver whose last attempt to connect has failed
- **WHEN** the Remote asks for the entity states while the driver makes the next attempt
- **THEN** the answer comes at once and holds the switch with the state `UNAVAILABLE`, and the Remote gets the state `OFF` once the driver is connected

### Requirement: With the Home Assistant component the states are read for each request

With the Home Assistant component, the driver SHALL ask the component for the states each time a Remote asks for the available
entities or the entity states, and SHALL answer when the component has answered, at most after 5 seconds. An entity that is missing in the answer
SHALL no longer be offered if the Remote asked for the available entities, and SHALL stay offered if it asked for the entity states.

#### Scenario: Several entities are added

- **GIVEN** a Remote that uses no entity and is offered all of them
- **WHEN** it subscribes to one and asks for the entity states
- **THEN** the other entities are still offered

#### Scenario: No answer of the component

- **GIVEN** a request of a Remote that was answered after 5 seconds, because the component did not answer
- **WHEN** the Remote asks again
- **THEN** the driver asks the component again

### Requirement: A request to the component names the entities of all Remotes

A request for states to the component, and the subscription of changes, SHALL name a Remote that is awake, and the entities that the connected
Remotes use. While one of the Remotes uses none, the request SHALL name no entity, for which the component gives all. When a Remote uses a new
entity, the driver SHALL read the states again.

#### Scenario: New entity is used

- **GIVEN** the component is installed, and `switch.desk_lamp` is offered and has changed since, which the component did not report
- **WHEN** the Remote subscribes to it and asks for the entity states
- **THEN** the answer holds the current state

#### Scenario: Two Remotes with the component

- **GIVEN** a Remote that uses `switch.desk_lamp`, and the component is installed
- **WHEN** another Remote connects and asks for the available entities
- **THEN** the first Remote still has `switch.desk_lamp`, gets its changes and can switch it

### Requirement: New, changed and removed entities are told at once

When Home Assistant reports an entity the driver does not offer yet, or one whose name, features, device class or options have
changed, the driver SHALL send its definition to each Remote that is awake. When an entity is removed or gets another identifier, the driver
SHALL tell the Remotes that it is gone. A Remote in standby SHALL be told after its wake-up, and one whose firmware does not know these messages
with its next request.

#### Scenario: New scene

- **GIVEN** no component, and a Remote that is awake
- **WHEN** `scene.movie_night` is added to Home Assistant
- **THEN** the Remote gets the definition of the new button

#### Scenario: Entity removed and added again

- **GIVEN** a Remote that uses `switch.desk_lamp`
- **WHEN** the entity is removed from Home Assistant, and added again later
- **THEN** the Remote is told that it is gone, later gets its definition again, and can use it as before

#### Scenario: New name

- **GIVEN** `switch.desk_lamp` with the friendly name "Lamp"
- **WHEN** the friendly name is changed to "Desk"
- **THEN** the Remote gets the definition with the new name

### Requirement: Entities stay known without a connection

Once the driver has loaded entities, it SHALL answer requests for the available entities and the entity states also while Home Assistant
cannot be reached. The entities SHALL then have the state `UNAVAILABLE`, as `connection-lifecycle` defines.

#### Scenario: Home Assistant stops

- **GIVEN** a driver that has loaded the entities, and a Home Assistant server that stops
- **WHEN** a Remote asks for the entity states
- **THEN** the answer holds the entities it uses with the state `UNAVAILABLE`
