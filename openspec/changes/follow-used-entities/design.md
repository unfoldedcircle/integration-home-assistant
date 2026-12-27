# Design

## Context

See [proposal.md](proposal.md) for the reason. This design is about the path without the Unfolded Circle component.

### Current State Analysis

Measured at `85c3301` (`sdk-migration`). Paths are relative to `crates/`.

- **The subscription** (`ha-client/src/core/component.rs:314`, `on_missing`): when the component is not found, the core sends `subscribe_events` for `state_changed`. Every event is read by `change_of` (`:428`),
  which takes the identifier, the new state and `time_fired`, and drops the rest. When the component is found later, `on_found` (`:294`) ends the subscription.
- **The states** (`component.rs:163`, `get_states`): without the component the request is `get_states`, whatever entities are named. The catalog asks for it after each connection
  (`intg-hass/src/catalog.rs:269`, `start`, with `Then::Whole`), and gives the result to the SDK with `replace_all` (`:479`, `states`).
- **Before the states**, the catalog reads the display list, the translations and the Assist pipelines (`catalog.rs:353`, `read`), and waits for them up to 3 seconds. They are kept for a series of attempts
  (`intg-hass/src/home_assistant.rs:213`, `Series`), which ends when no Remote needs the connection: each wake-up reads them again.
- **A request of a Remote** (`catalog.rs:457`, `refresh`): without the component only the display information is read, and the states only if something is known to be outdated. The changes of all entities
  have kept the list current.
- **The used entities** (`catalog.rs:71`, `RemoteView::update`): the identifiers of all Remotes with `Subscribed::Only`. A Remote with an empty set, or with `Subscribed::AllBut`, sets `everything`, which is
  for the component. The client gets the set with `set_subscribed_entities` (`ha-client/src/client.rs:195`), and uses it only with the component (`component.rs:199`).
- **The short form is read already** (`catalog.rs:190`, `read_short`) for the media players that are followed for groups, with the component only (`:573`, `others`). `fake-ha` answers
  `subscribe_entities` (`fake-ha/src/entities.rs:243`).
- **The clock** (`home_assistant.rs:398`): `time_fired` of every change goes to `learn_clock`.

### What Home Assistant provides

Read in the source of Home Assistant (`dev`, `websocket_api/commands.py` and `messages.py`) and tried on a Home Assistant 2026.12.3 with 656 entities, on 2026-12-27, with requests that change nothing.

- `subscribe_entities` exists since 2022.4 (core#67891), with `entity_ids` from the start. The filter `include` and `exclude` came with 2024.8.
- The result is a plain success. The first event follows at once, with the whole state of every named entity that exists. An entity that does not exist is left out without an error. Home Assistant
  starts to follow before it sends the states, so no change is lost in between.
- A later event has one change. The same 173 changes came on both subscriptions, in the same order.
- **An empty list of `entity_ids` means all entities.**
- `lu`, or `lc` when the state changed, was equal to `time_fired` in all 173 events. By the source, a change always has one of them.
- An entity that is named and added later comes with an `a` event. A removed one comes in `r`.
- A subscription cannot be changed.

| | Today | With `subscribe_entities` |
|---|---|---|
| States of all entities | `get_states`: 297 kB | First event without a filter: 168 kB |
| States of 5 entities | — | 1.1 kB |
| 173 changes of all entities | 213 kB, 1229 bytes each | 28 kB, 162 bytes each |
| Display list, translations, pipelines | 102 kB, 62 kB, 1 kB | The same |

### What the SDK provides, and what it does not

The registry keeps the entities over a disconnect. A hub is *loaded* from `EntityList::replace_all` until its connection ends (`ucr-integration` at `2803f5f`, `engine/core.rs:1025`). While it is not loaded,
a request of a Remote for the entities or their states waits. While it is loaded, the SDK calls the refresh function of the driver before it answers (`core.rs:2657`).

Two things were missing, and were asked of the SDK as one request (gate, task 1.2), since a workaround is not planned. Both came with the revision `e04c7f8` as `EntityList::replace`
([integration-rust-sdk#253](https://github.com/unfoldedcircle/integration-rust-sdk/issues/253)). This is what was missing:

1. **A list for a part of the hub that makes it loaded.** `replace_all` takes the whole list and removes every other entity. `apply` removes nothing and does not make the hub loaded. Needed: a list given
   for named identifiers. Of these, the entities that are not in the list are removed, the other entities of the hub stay, and requests for the entity states are answered.
2. **A refresh for a request that waited for the load.** Before it, the refresh was not called for a hub that was not loaded, since the driver read the whole list anyway. With a part of the list, a request for
   the available entities that came while the driver connected would be answered with what the registry has: right after a setup, an empty list. Needed: such a request gets its refresh before the answer.

As long as the whole list was never given, a request for the available entities whose refresh fails or takes too long is answered with 503 and `ENTITIES_LOADING`, and so is a command for an entity the driver does not have.

## Goals / Non-Goals

**Goals**: after a wake-up, what the driver reads does not depend on the size of the installation. A Remote gets the states of its entities as soon as Home Assistant has sent them. The driver is not woken by
changes no Remote uses.

**Non-Goals**: the path with the component; a smaller display list; other filters of `subscribe_entities`; a fallback to `state_changed` for an old Home Assistant.

## Decisions

### D1. One subscription for the used entities

Without the component the client core keeps one `subscribe_entities` with the identifiers the Remotes use, in the place of `state_changed`. It is sent when the component is not found, and again when the set
changes: `unsubscribe_events` first, then the new one, as with the component. The first event of the new one brings every state, so the time between the two loses nothing.

- **No used entity:** no subscription. The core never sends an empty list.
- **A Remote that subscribed to all entities** (`Subscribed::AllBut`): no `entity_ids`. The first event is then the whole list, and takes the place of `get_states`.
- **A Remote with an empty set** has not subscribed yet, or uses nothing. It counts as "uses nothing" here. For the component it stays as it is: a request that names no entity.
- **An identifier that is not one of Home Assistant** can be among the used entities: the voice assistant of the driver, `assist`. Home Assistant refuses the whole subscription if one is named, and D7
  would then end every connection. Only identifiers in the form of Home Assistant are named. The others are never counted as missing. If none is left, it is as with no used entity.

*Alternative:* `subscribe_entities` without a filter for everybody. Rejected: it is the small change, but every change of the installation still wakes the driver, and a connection still reads all states.

*Alternative:* add the followed players of D6 to this subscription. Rejected: they must not be offered, and the two sets change for different reasons.

### D2. The core adds a change to the last state

The client core keeps the last state of each followed entity and reports whole states, as today: `StateChanged` with the time from `lu` or `lc`, and `Removed`. The first event of a subscription is
reported as one event with all its states, and with the named entities that are missing. With no used entity the event comes too, empty, so that the driver above always waits for the same thing. It has a number that
rises with each other set and each request to send the subscription again: by it the driver knows an event that was on its way before. The driver above does not know the short form. The reader of the short form moves from the catalog into the client,
and the followed players use the same one.

*Alternative:* merge in the catalog. Rejected: the core already owns what a state subscription means (ADR 0005 item 2), and it is tested there without I/O.

### D3. A connection gives the used entities to the SDK

When the first event has come, the catalog converts its states and gives them with the new list of the SDK (gate) for the used identifiers: the hub is loaded, a used entity that is missing is removed, and
the other entities stay as they were. With no used entity the list is empty and given at once. With a Remote that subscribed to all, the list is the whole one, and `replace_all` as today.

When the used set grows, the first event of the new subscription has the state of the new entity, and the catalog gives it the same way. An entity the registry does not have yet is added by it. First
states of a set that was replaced before they were given, such as those that wait for the display information, are dropped: the SDK answers a request for the entity states that waits for the load as soon as
the hub is loaded, and it would be answered without the entities of the new set, whose first states follow.

The call is `EntityList::replace` with the used identifiers. An entity of the list that is not among them is taken with a warning, so the identifier of the voice assistant is named as well when it is in the
list.

### D4. The whole list is read when a Remote asks for it

A request for the available entities reads `get_states` and gives the result with `replace_all`, each time. A request for the entity states reads nothing: the subscription has kept them current. While a new subscription is on its way, the refresh waits for its first event, so that the answer has an entity a Remote subscribed to just before. If
something is known to be outdated (an empty state, texts in another language of the Remote), the subscription is sent again before the request is answered. A changed language alone reports no value again
(`sensor-entity`), so it is not sent at once.

Entities no Remote uses are therefore as old as the last request for the available entities. A Remote shows them only in the list to choose from, which it asks for.

*Alternative:* `get_states` also on the first connection after a start. Rejected: with item 2 of the SDK request it is not needed, and it would keep one slow path.

*Alternative:* `subscribe_entities` with `include.domains`, ended after the first event, for the whole list: 136 kB instead of 297 kB here. Rejected for now: it needs Home Assistant 2024.8 and a
fallback, for a request a user makes while configuring.

### D5. Display information and pipelines are kept between connections

They move from the series to the connector, and are kept without a condition. A connection converts the first states with them at once, and reads them again in the background, once. If what was read is
different, the subscription is sent again, and the entities are given with the new information. The first connection after a start waits for them as today, at most 3 seconds. A request for the available
entities reads them before `get_states`, as today.

A request for the available entities that comes while the driver connects is told about the first states of that connection, and then answered with the whole list. If those states have waited for the display
information, it is at most 1 second old by then and is not read a second time: after a silent display list the answer would otherwise come after 6 seconds, and the SDK waits 5. A reading that is still on its
way is taken as well, and none is started next to it.

*Alternative:* read them only for a request for the available entities. Rejected: a changed precision or translation would show only after a visit to the web configurator.

*Alternative:* drop them, and what is kept of the entities for their commands, when the settings or the address change, since it could be another Home Assistant. Rejected: an installation has one Home
Assistant, and the change is a repeated setup or a new address of it. The lights and numbers then had no range until their states were read again: a colour temperature was set in the default range, and a step
of a number was refused.

### D6. The followed players, without the component too

`Catalog::others` no longer returns nothing without the component: the players of the same integration that no Remote uses are followed with their own subscription, as with the component. While a Remote is
subscribed to all, they are in the main subscription and are not followed again.

Whether a used player can be grouped is known from its state. While Home Assistant starts, that state can come after the first states, so the players to follow are worked out again with each change of a media
player. For a change that alters nothing about them this is one pass over the used entities and the players of the registry, a few microseconds, and nothing is sent.

### D7. An old Home Assistant ends the connection with a clear error

A refused subscription closes the connection with 1007, as a refused `state_changed` today. For `unknown_command` the log names the version of Home Assistant and 2022.4. The README states the requirement.

### D8. A command is sent once Home Assistant has accepted the token

A command does not wait for the states today: the SDK holds a command of a Remote only until the driver reports the connection (`Link::connected`), at most 1.5 seconds (its connect wait), and does not look
at whether the hub is loaded. A command handler sends its `call_service` through the client directly, not through the catalog.

But the driver reports the connection only at `Event::Ready` of the client (`intg-hass/src/home_assistant.rs`): after `auth_ok`, the answer to `unfoldedcircle/info` and, without the component, the answer to
the subscription. That is a definition taken over from the released driver (`connection-lifecycle`, ADR 0006 item 2), and no need: Home Assistant takes a `call_service` right after `auth_ok`, and the core of
the client sends from the phase `Authenticated` on (`ha-client/src/core/mod.rs:413`).

With this change the driver hands the client to the command handlers and calls `Link::connected` at `Event::Authenticated`. `Event::Ready` still starts the catalog, since it says whether the component is
there. A Remote sees the entities as available two answers earlier, with the states it had; the current ones follow as before, and a request for them waits for the load.

*Alternative:* connected after the answer about the component. Rejected: it keeps one of the two waits for something a command does not need.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Identifiers in `entity_ids` | None in the driver: what the Remotes use | Home Assistant takes messages up to 4 MB, which is about 100,000 identifiers |
| Kept last states in the core | One for each followed entity; all entities for a Remote that subscribed to all | No limit. With all entities it is the size of the first event, 168 kB of JSON for 656 entities |
| Wait for the first event | None of its own: the heartbeat ends a connection that is dead | A request of a Remote is answered after its 5 seconds |
| Wait of a Remote for its answer | 5 seconds, by the SDK | The answer has what the registry has, and the changes follow |
| Subscriptions that are replaced | One after the other; a set that changes meanwhile is sent after the answer to the one before | Nothing is dropped: the last set counts |
| Followed players | 200, as today | The first 200 by identifier, one warning |
| Wait of the first states for the display information | 3 seconds, as today, on the first connection after a start | They are given with what is known, which is nothing |
| Age of the display information that is not read again for a request for the available entities | 1 second, and only what the first states of the connection waited for | It is read again before `get_states` |
| Requests of a Remote that wait for first states | Those the SDK passes on: one for each kind and hub | Told when the first states come, the component is found, or the connection ends |

## Risks / Trade-offs

Failure Mode Analysis:

- [The first event does not come] → The heartbeat ends a connection that is dead, and the next one subscribes again. The subscription is not sent again on a connection that lives: Home Assistant sends the
  first event with the answer.
- [A used entity changes between `unsubscribe_events` and the new subscription] → The first event of the new one has its state.
- [A Remote sends its subscriptions in several messages after a wake-up] → Each one replaces the subscription. The states come again with each; they are a few kB. Only what is different is sent to a Remote.
- [Home Assistant is still starting, and a used entity is not there yet] → It is missing in the first event and is removed, as with `get_states` today. It comes with an `a` event when it is there, and is offered again.
  Between the connection and the first event a Remote shows the last state for a moment, as today. Seen in the device check 4.3 of `entity-catalog`.
- [The component is found after the own subscription] → The subscription is ended and the kept states are dropped, before the component is subscribed.
- [A request for the available entities comes while the driver connects] → With item 2 of the SDK request it gets its refresh. Without it the answer would be incomplete: this is why the change is gated.
- [The display information has changed during a standby] → The first states are converted with the old one. A moment later the entities are given again with the new one; a Remote gets the definitions that differ.
- [An entity no Remote uses is removed from Home Assistant] → It stays offered until the next request for the available entities. A Remote that subscribes to it gets it as removed with the first event.
- [A player that is followed for groups is removed during a standby] → It is missing in the first event of its subscription, and what was known of it is dropped then: it is no member, candidate or transfer
  source of another player, and the Remotes are told. A player that has left the entity registry is dropped when the registry is read, since it is not followed any more. Until then the groups known last
  hold, so a wake-up does not end a group for a moment. The players beyond the first 200, and all of a refused subscription, keep what was known of them last.
- [A repeated setup, or a new address of Home Assistant] → Nothing that is kept is dropped. The first states and the display information of the new connection replace it, as after a standby.
- [The clock difference is learned from fewer events] → Only the changes of followed entities count. A media player that plays reports its position, so the difference is known when it is needed. Until then
  the time is passed on unchanged, as today right after a connect.
- [A Remote subscribed to all entities on a large installation] → The core keeps every state. This is the traffic of today in a shorter form. A limit is not planned for it.
- [The subscription or the states are refused after the connection was reported] → The connection is closed with 1007 and made again, as today. A command sent in between was carried out.
- [Home Assistant changes the short form] → It is the subscription of its own frontend, unchanged since 2022.4. `fake-ha` and a device check with a current Home Assistant cover it.

## Migration Plan

An upgrade needs nothing but Home Assistant 2022.4 or newer. A rollback is a revert: nothing is stored.

Verification: unit tests of the client core without I/O for the short form, the kept states and the replaced subscription; tests of the catalog with the simulated Remote and `fake-ha`, which counts the
requests it gets; the connection tests of `ha-client`. Device checks on a Remote (tasks, group 6) measure the time from the wake-up to the first state, with and without this change.

## Open Questions

None. Decided by the maintainers:

- **FU-1, the shape of the SDK addition.** The two items above are what the driver needs. Their names and whether they are one call belong to the SDK. Proposed in [#253](https://github.com/unfoldedcircle/integration-rust-sdk/issues/253) and confirmed by
  the maintainer on 2026-12-27.
- **FU-2, display information in the background (D5).** It changes when a new precision shows after a standby: a moment after the states, instead of with them. Confirmed by
  the maintainer on 2026-12-27.
- **FU-3, connected after `auth_ok` (D8).** Decided by the maintainer on 2026-12-27.
