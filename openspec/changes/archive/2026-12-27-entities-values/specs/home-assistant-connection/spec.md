# home-assistant-connection Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
