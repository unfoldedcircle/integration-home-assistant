# entity-catalog Specification Delta

## ADDED Requirements

### Requirement: Without the Home Assistant component the used entities are followed

Without the Home Assistant component, the driver SHALL follow the state changes of the entities the connected Remotes use, and of all entities while a Remote is subscribed to all. It SHALL NOT receive the
changes of other entities.

#### Scenario: Used entity

- **GIVEN** no component, and a Remote that uses `light.kitchen`
- **WHEN** `light.kitchen` is switched on in Home Assistant
- **THEN** the driver receives the change, and the Remote gets it

#### Scenario: Entity that is not used

- **GIVEN** no component, and no Remote that uses `switch.desk_lamp`
- **WHEN** `switch.desk_lamp` is switched on in Home Assistant
- **THEN** Home Assistant sends the driver nothing

#### Scenario: Entity that is used from now on

- **GIVEN** no component, and `switch.desk_lamp`, which no Remote uses and which was switched on after the driver had read it as off
- **WHEN** a Remote subscribes to it
- **THEN** the Remote gets the state `ON`

### Requirement: Without the component all entities are read for a request for the available entities

Without the Home Assistant component, the driver SHALL read the states of all entities each time a Remote asks for the available entities, before it answers, and SHALL offer the entities they hold. An
entity it offered before that is not among them SHALL no longer be offered. The answer SHALL wait for it as "The entity states are current after a wake-up" defines, also when the request comes while the driver
connects.

#### Scenario: Entity added in Home Assistant

- **GIVEN** no component, a Remote that got the available entities, and `light.hallway` is added to Home Assistant afterwards
- **WHEN** the Remote asks for the available entities again
- **THEN** Home Assistant gets a request for all states, and the answer holds `light.hallway`

#### Scenario: Request right after the setup

- **GIVEN** no component, and a driver that was just set up and has not connected yet
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds the entities of Home Assistant, and is not empty

### Requirement: The driver keeps the entities the Remotes use current

After each connection to Home Assistant the driver SHALL read the states of the entities the Remotes use, and SHALL keep these current with the changes Home Assistant reports. An entity it offered before
SHALL stay offered with what was known of it, except a used entity that Home Assistant no longer has. An entity that has not changed SHALL cause no message to a Remote, whatever the
number of entities. With the Home Assistant component, the entities are those the component gives.

#### Scenario: Wake-up

- **GIVEN** no component, a Home Assistant with 2000 entities, and a Remote that uses 20 of them
- **WHEN** the Remote wakes up, and the driver has connected
- **THEN** Home Assistant got no request for all states, and the Remote gets the current states of its 20 entities

#### Scenario: Home Assistant is connected again and nothing has changed

- **GIVEN** no component, a Remote that is awake, and a connection to Home Assistant that breaks
- **WHEN** the driver is connected again
- **THEN** the Remote gets no message about an entity it does not use

#### Scenario: Used entity removed during the standby

- **GIVEN** no component, and a Remote that uses `switch.desk_lamp`
- **WHEN** the entity is removed from Home Assistant while the Remote is in standby, and the Remote wakes up
- **THEN** the Remote is told that it is gone

### Requirement: A change of an entity that is not followed is told when it is read

Home Assistant reports only the entities the driver follows. For any other entity that is new, changed or removed, the driver SHALL do what "New, changed and removed entities are told at once" defines when it
reads the states of all entities.

#### Scenario: Unused entity removed

- **GIVEN** no component, and a Remote that is awake and does not use `switch.garden_pump`
- **WHEN** the entity is removed from Home Assistant, and the Remote asks for the available entities
- **THEN** the Remote is told that it is gone, and the answer does not hold it

## MODIFIED Requirements

### Requirement: New, changed and removed entities are told at once

When Home Assistant reports an entity the driver does not offer yet, or one whose name, features, device class or options have
changed, the driver SHALL send its definition to each Remote that is awake. When an entity is removed or gets another identifier, the driver
SHALL tell the Remotes that it is gone. A Remote in standby SHALL be told after its wake-up, and one whose firmware does not know these messages
with its next request.

#### Scenario: New scene

- **GIVEN** no component, and a Remote that is awake
- **WHEN** `scene.movie_night` is added to Home Assistant, and the Remote asks for the available entities
- **THEN** the answer holds the new button

#### Scenario: Entity removed and added again

- **GIVEN** a Remote that uses `switch.desk_lamp`
- **WHEN** the entity is removed from Home Assistant, and added again later
- **THEN** the Remote is told that it is gone, later gets its definition again, and can use it as before

#### Scenario: New name

- **GIVEN** a Remote that uses `switch.desk_lamp` with the friendly name "Lamp"
- **WHEN** the friendly name is changed to "Desk"
- **THEN** the Remote gets the definition with the new name

### Requirement: Home Assistant Assist is offered as one voice assistant entity

When Home Assistant has at least one Assist pipeline with a speech-to-text engine, the driver
SHALL offer one more entity, of the type voice assistant and with the identifier `assist`.
Without such a pipeline it SHALL offer none.
The driver SHALL ask Home Assistant for the pipelines after each connection and each time a Remote asks for the available
entities, and with the Home Assistant component also each time a Remote asks for the entity states. The entity is defined by `voice-assist`.

#### Scenario: Assist is set up

- **GIVEN** Home Assistant has two Assist pipelines
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds exactly one entity of the type voice assistant, with the identifier `assist`

#### Scenario: No pipeline

- **GIVEN** Home Assistant has no Assist pipeline
- **WHEN** a Remote asks for the available entities
- **THEN** the answer holds no voice assistant entity

#### Scenario: Request for the entity states without the component

- **GIVEN** no component, and a driver that has read the pipelines on this connection
- **WHEN** a Remote asks for the entity states
- **THEN** Home Assistant gets no request for the pipelines

## REMOVED Requirements

### Requirement: Without the Home Assistant component all entities are followed

**Reason**: A Remote uses a small part of the entities, and every state change of the installation reached the driver.
**Migration**: "Without the Home Assistant component the used entities are followed" and "Without the component all entities are read for a request for the available entities".

### Requirement: The driver keeps the entities of Home Assistant

**Reason**: After a connection the driver reads the states of the used entities only, and a second request for the available entities reads all states again.
**Migration**: "The driver keeps the entities the Remotes use current" and "Without the component all entities are read for a request for the available entities".
