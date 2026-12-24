# entity-catalog Specification

## Purpose

The entities of the driver are those of a Home Assistant server: the driver has no list of its
own. This capability defines which Home Assistant entities the driver offers to a Remote, how they
are identified and named, how the available entities and the entity states are produced when a
Remote asks, which entities the driver follows, and to whom a change is reported. Where the
Unfolded Circle component for Home Assistant (the Home Assistant component) is installed, it
decides which entities a Remote is offered. The entity types are defined by their own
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

An offered entity SHALL have its identifier, its entity type, its name and its current
attributes, and the features, the device class and the options that the capability of its entity
type defines. It SHALL have no area and SHALL belong to no device.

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

### Requirement: The available entities are read from Home Assistant for each request

The driver SHALL keep no list of entities. Each time a Remote asks for the available entities,
the driver SHALL ask Home Assistant and answer with the entities Home Assistant returns at that
moment. Without the Home Assistant component it SHALL ask for all entities of Home Assistant.

#### Scenario: Entity added in Home Assistant

- **GIVEN** a Remote got the available entities, and `light.hallway` is added to Home Assistant afterwards
- **WHEN** the Remote asks for the available entities again
- **THEN** the answer holds `light.hallway`

### Requirement: The Home Assistant component decides which entities a Remote is offered

With the Home Assistant component, the driver SHALL NOT ask for all entities. It SHALL ask the
component for the entities of the Remote, naming the Remote and the entities subscribed, and
SHALL offer the entities the component returns, by the rules of this capability.

#### Scenario: Entities chosen in Home Assistant

- **GIVEN** the component is installed and returns `light.kitchen` and `switch.desk_lamp` for the Remote
- **WHEN** the Remote asks for the available entities
- **THEN** the answer holds these two entities, and the voice assistant entity if Assist is set up

### Requirement: A list of entities sent by the Home Assistant component is given once

When the Home Assistant component sends the driver a list of entities for the Remote while a
Remote is connected and not in standby, the driver SHALL keep that list and SHALL give it as the
answer to the next request for the available entities, without asking Home Assistant. The
request after that SHALL be answered from Home Assistant again.

#### Scenario: Entities configured in Home Assistant

- **GIVEN** the user chose `light.kitchen` for the Remote in Home Assistant, and the component sent it to the driver
- **WHEN** the Remote asks for the available entities twice
- **THEN** the first answer holds `light.kitchen` as the component sent it, and the second is read from Home Assistant

### Requirement: The entity states are read from Home Assistant for each request

Each time a Remote asks for the entity states, the driver SHALL ask Home Assistant and answer
with the identifier, the type and the current attributes of each entity returned. With the Home
Assistant component the driver SHALL name the Remote and the entities this Remote subscribed, and
answer with what the component returns.

#### Scenario: Without the component

- **GIVEN** no component, and a Remote that uses `light.kitchen`
- **WHEN** the Remote asks for the entity states
- **THEN** the answer holds `light.kitchen` with the attributes it has in Home Assistant at that moment

#### Scenario: With the component

- **GIVEN** the component is installed and the Remote subscribed to `light.kitchen`
- **WHEN** the Remote asks for the entity states
- **THEN** the driver asks the component for `light.kitchen` for this Remote, and answers with the entities the component returns

### Requirement: An answer goes to the Remotes that wait for it and are awake

The answer of Home Assistant SHALL be given to each connected Remote that asked for the available
entities or the entity states and is not in standby. A Remote in standby SHALL get no answer.

#### Scenario: Remote goes to standby before the answer

- **GIVEN** a Remote asked for the available entities
- **WHEN** it enters standby before Home Assistant has answered
- **THEN** the driver sends it no answer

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
connected Remote that subscribed to the entity and is not in standby. A change SHALL NOT be sent
to a Remote in standby. The capability of an entity type defines which changes it reports and
with which attributes.

#### Scenario: Subscribed Remote

- **GIVEN** a Remote that is awake and subscribed to `light.kitchen`
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** the Remote gets the change

#### Scenario: Two Remotes

- **GIVEN** two connected Remotes that are awake and subscribed to `light.kitchen`
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** both Remotes get the change

#### Scenario: Remote in standby

- **GIVEN** a Remote in standby that subscribed to `light.kitchen`, and a driver that stays connected to Home Assistant
- **WHEN** `light.kitchen` is switched off in Home Assistant
- **THEN** nothing is sent to the Remote while it is in standby

### Requirement: A Remote is named by its host name

When a Remote connects, the driver SHALL ask it for its version information and SHALL use the
host name in the answer as the name of the Remote towards the Home Assistant component. Until a
Remote has answered, the name SHALL be empty.

#### Scenario: Remote connects

- **GIVEN** the component is installed
- **WHEN** a Remote with the host name `remote-kitchen` connects and subscribes to `light.kitchen`
- **THEN** the driver tells the component the entity `light.kitchen` for `remote-kitchen`

### Requirement: An entity that is removed or renamed in Home Assistant is not reported

When an entity is removed from Home Assistant, or its entity identifier or its name changes
there, the driver SHALL send nothing about it to a Remote. The next answer to a request for the
available entities SHALL hold the entities, identifiers and names of that moment.

#### Scenario: Entity removed

- **GIVEN** a Remote that uses `switch.desk_lamp`
- **WHEN** `switch.desk_lamp` is removed from Home Assistant
- **THEN** the Remote gets no message about it, and the entity is missing in the next answer to a request for the available entities

### Requirement: Without a connection to Home Assistant, entity requests are answered as unavailable

While the driver has loaded no entities since its start, it SHALL answer a request for the available entities or the
entity states with the code 503 and a code that names the reason, and SHALL NOT answer with an empty list. While it
connects or loads the entities, the answer SHALL wait for them, at most 5 seconds.

#### Scenario: Home Assistant cannot be reached

- **GIVEN** a configured driver that was just started and whose Home Assistant server refuses connections
- **WHEN** a Remote asks for the available entities after an attempt has failed
- **THEN** the answer has the code 503 and the reason `DEVICE_UNREACHABLE`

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
