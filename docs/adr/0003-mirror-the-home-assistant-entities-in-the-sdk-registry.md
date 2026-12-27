# ADR 0003 — The Home Assistant entities are mirrored in the SDK's registry, typed, in one device

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-23                                                                   |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Amended**    | 2026-12-27, with the change `follow-used-entities`: items 1 and 4. After a connect the driver reads the entities the Remotes use, and the whole list when a Remote asks for the available entities |
| **Related**    | [ADR 0002](0002-move-the-driver-to-the-rust-integration-sdk.md), [migration plan](../sdk-migration/PLAN.md) (spike S1, prerequisites P1 to P5, P11 and P14, section 5.1), dispositions D-EC-5, D-EC-16, D-CL-4, D-CL-5, D-HA-4 |

## Context

The entities of this driver are those of a Home Assistant server: hundreds, on a large
installation thousands, and they change at any time. The driver of today keeps none. It asks Home
Assistant whenever a Remote asks for the available entities or the entity states, and passes
every state change on.

The SDK works the other way round (its ADR 0005): a driver registers its entities, each with a
command handler, and the SDK keeps their attributes, answers the requests of a Remote, sends a
Remote what changed, and replays what it missed in standby. A driver is not asked.

Spike S1 measured what registering every entity costs, with 500, 2,000 and 5,000 invented
entities in a realistic mix, in a release build on x86-64 against the SDK at `672ca83` (medians of
five runs; counts, sizes and heap carry over to a Remote, the times do not):

- 3.0 kB of heap per entity when all entities belong to one SDK device: 1.5 MB, 6.1 MB and
  14.9 MB. No task and no queue per entity. Without a device it is 12.9 kB and a task each.
- 9, 36 and 89 ms to register; 0.7, 3.3 and 9.4 ms to answer `get_available_entities`, a message
  of 82, 331 and 832 kB.
- A connected Remote gets one `entity_available` event per registered entity. The same list
  given again after a reconnect sends nothing if the driver compares the definitions, and one
  event per entity if it does not: the SDK does not compare a definition.
- A state change for an entity no Remote uses costs 8 µs of CPU, 5 µs more than parsing the
  event of Home Assistant. Nothing is sent for it.
- One device runs the commands of all its entities one at a time: a command behind one that
  takes 2 seconds is answered after 2 seconds, and of 40 waiting commands 8 are refused.
- `wanted` of the device is false until a Remote has subscribed to an entity that exists. For a
  new installation, and after every restart of the driver, no entity exists before the driver
  has connected: the driver would never connect, and a Remote gets an empty list.
- After a standby the SDK answers `get_entity_states` at once, with the states of before the
  standby (tested against `8dd17cb`): a driver does not hear of the request.

These last two are not special to Home Assistant. By the source of their clients and servers, the
hubs of IKEA and openHAB work the same way: the entities are known only after connecting, and
changes missed while disconnected are not repeated. So the SDK is asked for support for hubs
([#230](https://github.com/unfoldedcircle/integration-rust-sdk/issues/230)), and this driver
does not work around it.

## Decision

1. **The driver mirrors every Home Assistant entity it offers into the registry of the SDK**,
   with its attributes. The SDK answers the available entities and the entity states and
   delivers the changes. The driver keeps the mirror current for the entities the Remotes use:
   their states after each connect to Home Assistant, and between connects from the state
   changes it receives, which also show a used entity that is removed or renamed. The whole
   list, with every entity that is new or gone, is read when a Remote asks for the available
   entities; until then an entity no Remote uses stays as it was read last. Reading the whole
   list after each connect was decided first; but it made every wake-up of a Remote depend on
   the size of the installation, for entities nobody looks at. With the Home Assistant
   component the list is the one the component gives for the Remote.
2. **The registry is the only list of entities.** The driver keeps no second one, and no hashes
   of definitions. It gives the SDK the whole list in one step, and the SDK works out what is
   new, changed and gone, and sends nothing for the rest.
3. **All entities, the voice assistant entity included, belong to one SDK device**, which stands
   for the connection to Home Assistant and is a hub (#230). Its connection is what shows the
   entities as unavailable, and holds a command while the driver connects after a wake-up.
4. **The driver is connected to Home Assistant while a Remote is awake**, also before it has any
   entity: a hub is `wanted` for that time. When no Remote is awake it disconnects, always: the
   setting `disconnect_in_standby` goes, and a stored value is read and ignored. On a Remote the
   driver is suspended in standby, and Home Assistant closes a connection that does not answer
   its heartbeat, so an open connection does not survive a longer standby there. The states of
   the used entities are read again after each connect.
5. **A command handler sends the service call and returns**; it does not wait for the result of
   Home Assistant, as today. The result can take seconds, depending on the integration and the
   entity, and the Remote would give up on the command.
6. **Every entity type is a typed entity of the SDK.** `Raw` is not used. An attribute that Home
   Assistant no longer gives is left out of the change, as today, and a Remote keeps the last value.
   Withdrawing it, which a Remote gets as `null`, was decided first; but not every entity type of a
   Remote reads `null` as "no value", so a light that is off would show a value it does not have
   (amended with the change `entities-basic`, question EB-1). The tilt position of a
   cover is reported as today. The SDK can do both since `8dd17cb` (P11). Where a typed entity stays
   different from the living specs, the difference is agreed (section 5.1 of the plan) and a delta
   in the change of that entity type.
7. **State changes are not filtered in the driver.** Every change of an offered entity is given
   to the SDK. That includes the features of a media player, which with many integrations follow
   what it plays (question MP-1 of the change `media-player`).
8. **A request of a Remote waits for current entities, at most 5 seconds.** Before the SDK answers
   the available entities or the entity states, it asks the driver to bring them up to date, which
   is done when the driver has connected and read them. After 5 seconds it answers with what the
   registry has, and the changes follow as events. The driver does not show the entities as
   unavailable for that time, unless an attempt to connect fails: the SDK then reports Home
   Assistant as unreachable at once, and the entities are unavailable until the driver is
   connected. This is accepted for now (maintainer, 2026-12-23) and stays an open question: how
   often the first attempt after a wake-up fails, such as because the network is not back yet, is
   only known from tests on a Remote. They decide whether the SDK has to wait longer, or whether a
   Remote signals the wake-up too early.
9. **As long as no entities were ever loaded, the available entities are answered with 503** and a
   code that names the reason: `DEVICE_UNREACHABLE`, `DEVICE_UNAUTHORIZED` or `ENTITIES_LOADING`.
   A Home Assistant that has no entities to offer gives an empty list.

Alternatives considered:

- **The SDK asks the driver (a lazy provider).** No memory per entity, the list always as Home
  Assistant has it, and a list per Remote. Rejected: it needs an answer built by the driver for
  the available entities and for the entity states, and entities registered when a Remote
  subscribes, which is the second pool of entities the SDK was built to avoid. The measured
  cost of the mirror does not justify that.
- **Mirror the definitions, keep attributes only for subscribed entities.** Rejected: it saves
  0.7 of 3.0 kB per entity, and the driver would have to keep or fetch a state when a Remote
  subscribes.
- **No device, every entity on its own.** Rejected: 12.9 kB and a task per entity, and the
  driver would report unavailable for each entity itself.
- **A device per domain or per device of Home Assistant.** Rejected: they would all stand for
  the same connection, and the order of commands within such a group means nothing to a user.
- **`Raw` entities.** Rejected: the SDK then checks no parameter, which the maintainers decided
  it should (D-LT-6). The light as a typed entity gave the same definition and attributes.

What would decide for the lazy provider instead: a limit on the memory of the driver at rest
that does not grow with the installation (gate G2 read strictly), or the need to offer two
Remotes different lists through the Home Assistant component.

## Consequences

**Positive**

- The requests for entities are answered by the SDK, also while Home Assistant cannot be
  reached, once they were loaded: the defects D-EC-8 and D-EC-9 are gone, and of D-EC-16 only
  item 9 stays.
- A Remote that wakes up gets current states, as today, and is not left without an answer when
  Home Assistant is slow.
- A new or removed entity reaches a Remote when it happens, not with its next request.
- Changes go to the Remotes that subscribed, and what a Remote missed in standby is sent
  afterwards (D-EC-11, D-EC-12).

**Negative / costs**

- The memory of the driver at rest grows with the number of offered entities: 3 kB each.
  Accepted, and gate G2 allows for it.
- The move depends on the SDK: the support for hubs
  ([#230](https://github.com/unfoldedcircle/integration-rust-sdk/issues/230)), and a fix for a
  driver that is suspended before it has read that the Remote enters standby, and then keeps its
  dead connection ([#229](https://github.com/unfoldedcircle/integration-rust-sdk/issues/229)).
- A Remote that is connected when the entities are registered for the first time gets one event
  per entity. What that costs a Remote was not measured. It has to work with thousands of
  entities: gate G2 checks it on a Remote, and what fails there is a defect to fix.
- When Home Assistant needs more than 5 seconds after a wake-up, a Remote shows the states of
  before the standby until the answer has come, such as a light that was switched off meanwhile.
- When the first attempt to connect after a wake-up fails, a Remote shows the entities as
  unavailable for a moment, about half a second if the second attempt succeeds (item 8).
- A driver that does not run on the Remote can no longer stay connected through standby.
- The reasons of item 9 reach a user only when the Integration API and the clients of a Remote know
  the codes; until then they see "service unavailable".
- Behaviour changes that become deltas of the changes M6 and M7: the available entities carry
  no attributes; a changed feature, option or name is told to a Remote at once; the entity
  states hold the last value of an attribute that Home Assistant no longer gives; the differences in section 5.1
  of the plan, such as code 501 for an unknown command.
- With several Remotes all of them are offered the same entities, also where the Home Assistant
  component has a list per Remote. More than one Remote stays deferred (D-EC-13).
- A slow service call does not hold up other commands only as long as the handler does not wait
  for it.
