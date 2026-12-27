# Design

## Context

### Current State Analysis

Measured against `51a3e45`; line numbers are those of `crates/legacy/src`.

- **A request of a Remote is a request to Home Assistant** (`controller/handler/r2_request.rs:124-235`,
  `client/get_entities.rs:20-90`, `client/get_states.rs:20-90`): `get_states`, or `unfoldedcircle/entities/states` with the entities the
  Remote uses and its name. Both requests get the same answer.
- **The conversion** (`client/get_states.rs:95-234`) maps the domain to an entity type and calls a function for each type. What cannot be
  converted is left out with a warning.
- **State changes** (`client/event.rs:36-140`) go to every Remote. Changes of buttons are dropped, those of a removed entity cannot be read.
- **The entities a user chooses in Home Assistant** (`controller/handler/ha_event.rs:195-217`) are kept, and are the answer to the next
  request for the available entities, once.
- **Commands** (`client/service/mod.rs:42-120`) are sent and answered; nobody waits for the result.
- **The new driver** has a connection whose events are not used (`crates/intg-hass/src/home_assistant.rs`).

### What the SDK provides

`EntityList` takes a list in one step and compares it with what it has: `replace_all` for the whole list, `apply` for a part. `set_refresh`
calls the driver before a request of a Remote is answered, and waits at most 5 seconds; as long as a connection has not given its whole
list, the SDK waits for that list instead. After a failed attempt to connect it does not wait until the driver is connected again,
also not after a standby ([#251](https://github.com/unfoldedcircle/integration-rust-sdk/pull/251)). `Remotes` has the host name and the
subscribed entities. An entity that is removed stays configured in a Remote and is shown as unavailable. Nothing is missing.

## Goals / Non-Goals

**Goals**: every entity with the identifier it has today; states that are current whenever a Remote looks; one place that the entity
types plug into.

**Non-Goals**: light, cover, climate, select (M7a), sensor, number (M7b), remote (M7c), media player (M7d), voice (M9); a list for each of
several Remotes (D-EC-13).

## Decisions

### D1. A catalog for each connection

`Catalog` belongs to one connection and gives the SDK what Home Assistant reports, in the order in which it arrives:

| Event | For the SDK |
|---|---|
| The connection can be used, or the component was found | Read the states |
| The first answer on a connection | `replace_all` |
| A changed state | `apply` with a list of one |
| A removed entity | Remove it |
| Entities chosen in Home Assistant | `apply` |

Changes before the first answer are skipped: Home Assistant has put them into the answer, since it keeps the order.

### D2. A changed state is a list of one entity

The driver converts the state into the whole entity and lets the SDK compare. So a new entity, a new name and a new state are one
case, and the driver needs no second list to find out which it is. Cost: 24 µs for a change, with the simulated Home
Assistant and an SDK that has 5,001 entities, in an optimised build on x86-64.

- Alternative: update the attributes through a handle for each entity, and the definition only when it differs. Rejected: it needs the last
  definition of each entity in the driver, which ADR 0003 item 2 excludes.

The handles are kept for one purpose, to remove an entity.

### D3. Requests of a Remote

Without the component every change arrives, so a request is answered with what the SDK has. With the component only the entities in use
are reported. So each request reads the states again, as today:

- For the available entities the answer is the whole list. An entity that is not in it is removed.
- For the entity states it is not, and nothing is removed. The component answers with the entities in use and the chosen ones, and a
  user may be choosing from the others at that moment: with `replace_all`, the list would shrink with the first entity they
  add.

### D4. Entities chosen in Home Assistant

They are added at once, and the next request for the available entities is answered without asking the component, once, as today. The
entities offered before stay until the list is read again. EC-3.

### D5. The Remotes and the component

The component knows a connection by the name of one Remote, and is told the entities it uses.

- **The name** is that of the Remote that is awake and connected last: a Remote that connects again may still have its old
  connection. It is asked for when a Remote connects, and arrives a moment after the driver has started to connect. So the first list
  waits for it for up to one second; without a name the component would give the entities of no Remote.
- **The entities** are those that all connected Remotes use, and none, which means all, as long as one of them uses none. With one Remote
  that is the message of today. With several, a list for only one of them would take away the entities of the others, which work
  with the released driver.
- When a Remote uses a new entity, the states are read at once: the component has not reported that entity before. For a moment, the
  Remote can have its old state.

### D6. One module for each entity type

`entities::put` maps the domain to a module that has the conversion into a typed entity and the handler for its commands. `Commands`
calls the service over the connection of the moment. A type that has no module yet is not offered.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Entities | None, as today. 3 kB each in the SDK (ADR 0003), and a handle | — |
| The list of Home Assistant | `max_frame_size_kb`, as today | The connection ends and is made again |
| The wait of a request | 5 seconds (SDK) | Answered with what the SDK has; the rest follows as changes |
| The wait for the name of the Remote | 1 second, with the component only | The list is read without a name |
| Requests that wait for the connection | 4; the SDK makes one at a time | The SDK waits |
| Requests for the states | One; a newer one replaces it | Both are answered with the newer answer |
| The first list of a connection | 60 seconds | It is asked for again |

## Failure Mode Analysis

- [Home Assistant is starting and has only a part of its entities] → The others are taken back. A Remote shows those it uses as unavailable, until
  Home Assistant adds them: each one is a change of its state, and comes back with it. EC-1.
- [An integration of Home Assistant or the scenes are reloaded] → The same for a moment.
- [The states are refused] → The connection ends and is made again after the delay, as today.
- [Home Assistant does not answer the request for the states] → The heartbeat goes on, and the connection stays. Requests of a Remote are answered
  after 5 seconds with what the SDK has, and the next one asks the component again. The first list of a connection is asked for again
  after 60 seconds. Today a Remote gets no answer.
- [With the component, the driver connects again] → The list then has only the entities in use and the chosen ones. The others, which were
  offered until then, are taken back: a message for each, about entities no Remote uses. When Home Assistant restarts and the
  component is loaded after the driver has connected, all entities are offered first, and taken back when it is found. EC-1.
- [The connection ends while a request of a Remote waits] → The refresh fails, and the Remote gets what the SDK has.
- [An entity cannot be converted] → Left out of the list with a warning. When a known entity gets such a state, it keeps the one before, until
  the next whole list, which takes it back; the next good state brings it back. EC-5.
- [A Remote with a firmware that does not know the messages about new and removed entities] → The SDK does not send them. The Remote
  learns it with its next request, as today.
- [Two entities with the same identifier] → Home Assistant cannot have them.
- [The driver is slow and Home Assistant sends many changes] → The client stops reading, and Home Assistant buffers (ADR 0005 item 7).
- [A command for an entity that was removed] → 404 from the SDK. Today it is sent to Home Assistant, which refuses it unseen.
- [The component is found while a list is read] → It is read again; the older answer is ignored.
- [Names of the home in a log] → Entity identifiers are logged with a command, a removal and a warning, as today. States and names are not.

## Checked against a real Home Assistant

Home Assistant 2026.12.2 without the component, reading only, both drivers one after the other: 649 entities, of which both offer the
same 161 switches and buttons, with the same identifiers, types, names, device classes and states. The features of a button
differ, as agreed. The states after a wake-up were there after 0.02 seconds.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: unit tests of the conversions; the driver in process with the simulated Remote and `fake-ha`, with and without the
component; the comparison above. Device checks (tasks, group 4) need a Remote.

## Open Questions

Each has a default that this change follows. None blocks it.

- **EC-1, entities that Home Assistant does not have at the moment**, above all while it starts. Default: they are taken back and come back by
  themselves; meanwhile a Remote shows those it uses as unavailable, today with their last state. Alternative: keep them until
  Home Assistant has started. That needs two more messages to Home Assistant, `get_config` and a subscription to
  `homeassistant_started`, and with the component an entity can also be missing for another reason. With the component, the entities nobody
  uses come and go with each connection, which costs messages and changes nothing for a user.
- **EC-2, the availability of a button.** ADR 0003 item 7 gives every change to the SDK. So a Remote is told when a button becomes
  unavailable, today only with its next request (D-BT-1, kept in the baseline). A press is not reported in either case.
  Default: as the ADR says. Alternative: changes of buttons are not passed on, an exception to the ADR.
- **EC-3, entities chosen in Home Assistant.** The list a Remote gets next has the chosen ones and those offered before; today only the
  chosen ones. Taking the others back would make an entity in use unavailable if the list does not have it. The component (2.3.6) puts
  the entities in use into the list, so this is only a precaution. How to test it: `docs/sdk-migration/DIFFERENCES.md`.
- **EC-4, for M7d: features that change with the state.** Answered on 2026-12-24 with MP-1 of the change `media-player`: told at once.
- **EC-5, a known entity with a state that cannot be converted**, when the whole list is read. It is taken back, and a Remote shows it as
  unavailable until it has a good state. Today the driver says nothing, and commands still go to Home Assistant. No such entity is known, and none
  was found in the comparison; it could concern a light with a colour that has the wrong number of values. Default: this.
