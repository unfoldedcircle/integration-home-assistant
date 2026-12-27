# Design

## Context

### Current State Analysis

Measured against the implementation of `entities-basic`; line numbers are those of `crates/legacy/src`.

- **Sensors** (`client/entity/sensor.rs:78-131`, `:236-330`): Home Assistant gives every state as text. A value is a number by four rules, one of
  which is the display precision; the option `decimals` comes from it as well.
- **The display list** (`client/entity_registry.rs:122-169`, `client/get_states.rs:26-58`): read after the authentication and before each request for
  states, with the translations of the integrations that have translated sensors and of the sensor component. Each of the three
  requests has 5 seconds.
- **Translations** (`client/translations.rs:41-120`): looked up when a value is converted, only for texts of the domain `sensor`.
- **The language** (`controller/handler/r2_response.rs:36-60`): asked of a Remote; a new one makes the driver read the translations again.
- **Numbers** (`client/entity/number.rs:46-176`, `client/service/number.rs:42-150`): the range, the value and the expected value of each number are kept
  in the client. A command is rounded and limited with them.

### What the SDK provides

Typed entities for both. `RemoteInfo` has the language of a Remote outside a setup, which D-SE-8 needed. A sensor has no commands. `HaClient::request` sends
the two kinds of requests; it must not be awaited where the events are read (ADR 0005). Nothing is missing.

## Goals / Non-Goals

**Goals**: a Remote shows the same values as with the released driver, and a command of a number sends the same value.

**Non-Goals**: a translated label (D-SE-5), the option `native_unit` (D-SE-4), the values in a new language without a change (D-SE-6),
`counter.reset` (D-NU-12).

## Decisions

### D1. Reading is two steps, as today

First the display list with the translations, then the states. The catalog does so for the first list of a connection and for each request of
a Remote. The requests run beside the reading of the events, as a future that the same loop polls and that ends with the connection. The two
requests for translations run side by side. A request that comes while the display information is read waits for the same reading.

On a real Home Assistant with 649 entities the first step took about 10 ms: 5 for a list of 107 kB, and 5 for 121 kB of texts. So the states
after a wake-up are later by that time, and nothing has to be guessed or corrected afterwards.

- Alternative: give the list with the display information of the last connection, and correct it. Rejected: more states of the driver, and a
  Remote sees a value change, for 10 ms.

Without the component, a request of a Remote reads the states again only if something is not known already (`entity-catalog`, D3): the display
information has changed since the last whole list, or a state has become empty. Both drivers skip the event of an empty state. The released one
gets it with the next request, since it reads everything each time. The client passes the event on, so that the catalog knows.
EV-3.

### D2. One value for the display information

`Display` has the precisions, the translation keys and the texts of the sensors. It is replaced as a whole, and can be compared with the one before.
It lives as long as the client of the released driver: it stays when a connection is lost and made again, so that a failed request
changes nothing, and is forgotten with a standby or another address. That is a `Series` of the connector (`connection-lifecycle`, D3).

### D3. The language is that of the named Remote

`RemoteView` (M6) gets the language of the Remote it takes the name from, turned into a language of Home Assistant. When it changes, the
display information is read again (with several Remotes, see EV-5); values that follow use it, and the next request of a Remote reads the states again. States that are just being
read are read again after it, so that the first list has the language of a Remote that tells it a moment late.

### D4. The numbers are kept next to the ranges of the lights

`Commands` keeps for each number the range, the value and the expected value with its time. The handler calculates the service call and notes the
expected value before the call is sent, since the report of Home Assistant could otherwise come first; when it cannot be sent, the one
of before counts again. The SDK runs the commands of one entity one after the other, so no step is lost. The state of a
number goes with the entity.

A number that is not offered has no handler, so its range is always known when a command arrives. A command for one that is not offered is answered with 404
by the SDK.

### D5. The arithmetic is carried over

The rounding to 15 digits, the grid of the steps, the multiples of a counter and the number of decimal places are taken over with their tests.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Reading the display information | 3 seconds in all | The information of before is used, and the states are read |
| Its size | The frame size limit (D-SE-12); of the texts only those of sensor states are kept | The connection ends and is made again |
| Numbers kept | One for each number that is offered | — |
| The expected value of a number | 2 seconds | The value of Home Assistant counts |

A Remote waits at most 5 seconds for both steps (SDK). Today the display list alone has 5 seconds, and the Remote gets its answer after that. With 5 seconds for
the first step the SDK would answer before the states are read: the first request with 503, and a later one with the old states. So the first step has 3 seconds. EV-4.

## Failure Mode Analysis

- [Home Assistant refuses or does not answer the display list] → As today: the precisions and texts of before, and none if there are none. A sensor that is
  numeric only because of its precision is then a text.
- [The translations fail] → Precisions are used, and texts are not translated.
- [The language of the Remote is not known when the first list is read] → English, as today. When it arrives, the next request of the Remote reads the states again.
- [A unit of measurement that is no text, such as `null`] → The sensor has no unit. EV-6.
- [The display list changes in Home Assistant] → A Remote gets it with its next request (D-SE-6).
- [A state change arrives between the two steps] → Before the first list it is skipped, since the states follow. Later it is converted with the information of before,
  and the states that follow correct it.
- [A sensor is new in Home Assistant] → It is offered at once, without its precision and translation. The next request of a Remote reads the display
  information, finds it changed, and corrects the sensor.
- [A command of a number with `step` `null`, or a `duration` that is no whole number] → `null` counts as no step, and the `duration` is refused with
  400: the rules of the SDK for every command. Today it is the other way round. A Remote sends neither.
- [The component is found, or a request comes, while the display information is read] → One reading at a time: the states that are read
  afterwards are for all.
- [A command of a number while its value is not known, such as unavailable] → 503 for a calculated step, as today.
- [The connection ends after a command of a number was sent] → The expected value counts for 2 seconds, as today.
- [An option of a number the SDK does not take] → None: the step is at least 0.000001 and the decimal places at most 6 already.
- [Values and names in a log] → The log has the number of precisions and texts, as today.

- [The state of an entity becomes empty, such as a text that is cleared] → As today: a Remote gets it with its next request.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: the unit tests of the released driver for values, translations and arithmetic; tests with the simulated Remote and `fake-ha`,
which has a display list and translations; both drivers side by side with generated sensors and numbers, and on a real Home
Assistant, reading only. Device checks (tasks, group 5) need a Remote.

### Results

With the implementation, on 2026-12-24:

- **States.** 28,000 comparisons of generated definitions and attributes of sensors, binary sensors, numbers, input numbers and counters, after connecting and
  after four rounds of changes, in two runs. No value, unit, device class, option or name differed. The definition of a sensor has an empty list of features now.
- **Commands.** 2,880 commands for numbers to each driver gave the same answers and the same calls. An unknown command and a command to a sensor are answered with
  501.
- **A real Home Assistant 2026.12**, reading only, with a Remote in German: the 508 entities of both drivers were the same, with every value.
- The comparison found the empty state (D1): since `entity-catalog` the driver had no way to see it.
- **An independent review** found that an unanswered display list took all the time a Remote waits, which gave 503 instead of the entities (EV-4). It also found that requests
  took 5 seconds each when the component was found during a reading and no Remote had told its name, since `entity-catalog`. Both are corrected, with tests. Its own
  comparison, about 14,000 definitions and attributes and 1,440 commands, had no other differences.

## Open Questions

Each has a default that this change follows. None blocks it.

- **EV-1, a new display precision or a new language while the driver is connected.** Today a Remote gets it with its next request, or when the value changes
  (D-SE-6). The SDK would allow telling it at once, by reading the states again when the language changes. Default: as today.
- **EV-2, a changed range of a number.** Told at once, by ADR 0003 item 7; the living spec says that a Remote gets nothing (D-NU-2, deferred until a
  Remote supports it). Default: told at once, as for every definition. Listed here since it is a slider that can change under the finger
  of a user.
- **EV-3, a state that becomes empty.** A Remote gets it with its next request, and shows the text of before until then. It could be told at once, like every other
  change. Default: as today.
- **EV-4, the time for the display information.** Today Home Assistant has 5 seconds to answer the request for the display list, and up to 5 more for each request for texts. With the SDK a
  Remote waits 5 seconds in all, so this has to be shorter for the states to come in time. It is 5 to 10 ms on a real Home Assistant. When it takes longer than the limit,
  precisions and texts are those of before, or missing until the next request. Answered on 2026-12-24: 3 seconds in all.
- **EV-5, Remotes with different languages.** Today the language is the one of the Remote that answered last. Default: the one of the Remote whose name Home Assistant gets,
  which is awake and connected last (D3). A single Remote sees no difference.
- **EV-6, a unit of measurement that is no text.** Today a Remote gets the value as it is, such as `null`. The SDK takes only a text, so the sensor has no unit. No such sensor is
  known. Default: this.
