# Proposal

## Why

Without the Unfolded Circle component, the driver reads the states of all entities of Home Assistant after each connection, and gets every state change of the installation, each with the whole old and new
state. A Remote uses a small part of them. On a Home Assistant with 656 entities, measured in December 2026, the list of states is 297 kB, and 45 seconds of changes are 173 events with 213 kB. The driver
disconnects in standby, so all of this is read again each time a user picks up the Remote, before the first state is shown.

Home Assistant can do the filtering: `subscribe_entities` with `entity_ids` gives the states of the named entities at once, and then only what has changed of them, in a short form. The same 173 events are 28 kB
in that form, and the states of five entities 1.1 kB. ADR 0007 (pull request #229) names this as the way to lower the traffic.

**Gates:** the changes `entity-catalog`, `entities-values` and `speaker-groups` are archived, since the deltas are written against their requirements. The SDK has a list of entities that is not the whole
one and still says that the hub is loaded (design, "What the SDK does not provide").

## What Changes

- **Without the component, the driver follows the entities the Remotes use**, with `subscribe_entities` and their identifiers, and no longer `state_changed` of all entities.
- **A connection reads the states of the used entities only.** They come with the subscription. `get_states` is sent when a Remote asks for the available entities, and no longer after each connection.
- **The display information and the Assist pipelines are kept from one connection to the next.** The first states after a wake-up are converted with them at once. They are read again in the background.
- **A command is sent as soon as Home Assistant has accepted the token.** It no longer waits for the answer about the component and for the subscription.
- **An entity that no Remote uses is current when a Remote asks for the available entities**, and not in between. A new entity of Home Assistant is offered with that request, as with the component today.
- **The media players that can be in a group with a used one are followed without the component too**, as with it.
- **BREAKING: Home Assistant 2022.4 or newer is required.** Older versions do not have `subscribe_entities`. By the analytics of Home Assistant, a handful of installations are that old.

Not part of it: the path with the component, whose messages stay as they are; the feature `coalesce_messages` (ADR 0007); a smaller display list.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `home-assistant-connection`: the subscription without the component, the short form of its events, when `get_states` is sent, and the oldest Home Assistant.
- `entity-catalog`: which entities are followed and kept current without the component, and when the others are read.
- `connection-lifecycle`: a connection counts as usable once it is authenticated.
- `media-player-entity`: the clock difference is learned from the time of a change in the short form.
- `sensor-entity`: when the display list is read without the component, and how long what was read is kept.

## Impact

**Integration API.** No new message. A Remote gets the same answers and events for the entities it uses. For an entity it does not use, `entity_available` and `entity_removed` come with its next request for the
available entities instead of at once.

**Home Assistant WebSocket API.** `subscribe_entities` with `entity_ids`, or without for a Remote that subscribed to all entities, and `unsubscribe_events` for it. `subscribe_events` for `state_changed` is no
longer sent. `get_states`, `config/entity_registry/list_for_display`, `frontend/get_translations` and `assist_pipeline/pipeline/list` are sent less often.

**Stored data.** None. Identifiers, configuration and identity stay as they are. An upgrade needs nothing, except a Home Assistant that is not older than 2022.4.

**Dependencies.** None. The SDK moves to a revision with the addition of the gate.

**Decisions.** ADR 0003 is amended in items 1 and 4: the mirror has the used entities after each connect, and the whole list when a Remote asks for it. ADR 0006 is amended in item 2: connected means authenticated.
