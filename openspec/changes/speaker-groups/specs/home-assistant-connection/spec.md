# home-assistant-connection Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
