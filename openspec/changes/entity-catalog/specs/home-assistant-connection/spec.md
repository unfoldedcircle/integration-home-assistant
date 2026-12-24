# home-assistant-connection Specification Delta

## MODIFIED Requirements

### Requirement: A state change is read from the event of a subscription

Of an event with the `id` of its state subscription, the driver SHALL read `event.data.entity_id`,
`event.data.new_state.state`, `event.data.new_state.attributes` and, where present,
`event.time_fired`, and nothing else. A `new_state` of null SHALL mean that the entity was removed. An event without `new_state`,
with an empty state or an entity identifier without a dot, or with an `id` that is not one of the driver SHALL be ignored.

#### Scenario: State change

- **WHEN** Home Assistant sends a `state_changed` event for `light.kitchen` with the new state `on`
- **THEN** the driver takes the state `on` and the attributes of the new state for `light.kitchen`

#### Scenario: Entity removed

- **WHEN** Home Assistant sends a `state_changed` event for `switch.desk_lamp` whose `new_state` is null
- **THEN** the driver no longer offers `switch.desk_lamp`

### Requirement: Without the component the driver asks for all states

To get entities without the component, the driver SHALL send `get_states` with nothing but its
`id` and `type`, once for each connection as soon as it can be used. Of each state in the result it SHALL read `entity_id`, `state` and
`attributes`. When there is no answer within 60 seconds, it SHALL ask again. When Home Assistant answers with a failed result, the driver SHALL
close the connection with the close code 1007.

#### Scenario: States request

- **GIVEN** the component is not installed
- **WHEN** the driver has connected to Home Assistant
- **THEN** the driver sends `{"id": <n>, "type": "get_states"}`
