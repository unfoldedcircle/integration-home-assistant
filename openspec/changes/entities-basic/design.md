# Design

## Context

### Current State Analysis

Measured against `75872cb`; line numbers are those of `crates/legacy/src`.

- **Lights** (`client/entity/light.rs:15-91`, `:189-259`; `client/service/light.rs`): features from the colour modes, the colour as hue and
  saturation, the colour temperature as a percentage of the range of the light. The range of each light is kept for the commands
  (`client/event.rs:113-131`).
- **Covers** (`client/entity/cover.rs`, `client/service/cover.rs`), **climate devices** (`client/entity/climate.rs`, `client/service/climate.rs`)
  and **selects** (`client/entity/select.rs`, `client/service/select.rs`): a table each.
- **An attribute without a value** is left out of the message, and a Remote keeps the last one. The only `null` is a temperature of a
  climate device that Home Assistant gives as `null`.
- **`crates/intg-hass/src/entities/`** has a module for each entity type and `Commands` for the service calls (M6).

### What the SDK provides

A typed entity for each of the four, which checks the parameters of a command. An attribute that an update leaves out keeps its value,
also in the entity states; an attribute can be withdrawn, which a Remote gets as `null`. **For an entity the SDK has already, a
new list does not replace its handler.** Nothing is missing.

## Goals / Non-Goals

**Goals**: a Remote sees the same as with the released driver.

**Non-Goals**: tilt (D-CV-1), effects and the colour mode `white` (D-LT-4, D-LT-5), fan modes, an automatic mode and the temperature unit of a
climate device (D-CM-1, D-CM-2, D-CM-4).

## Decisions

### D1. The conversions are carried over

One module for each type, with the tables and the rounding of the released driver. The conversion of a colour from xy and rgb is
its calculation in the same precision, without the part for the gamut of a lamp, which nothing used.

### D2. An attribute without a value is left out

ADR 0003 item 6 says that it is withdrawn, as `null`. Checking what a Remote makes of it showed that not every entity type reads `null`
as "no value": it can be replaced by a default, and a light that is off would be shown as dimmed to a value it does not have. So the
driver keeps the behaviour of today, and ADR 0003 is amended. EB-1.

What stays different: the SDK keeps the last value and gives it with the entity states, and with the changes that a Remote missed in a standby
while another Remote was awake. Today these have only what Home Assistant gives at that moment:

- A light that was switched off has its last brightness.
- A light that shows a colour temperature has its last hue and saturation as well, and the other way round.
- An unavailable cover has its last position, an unavailable select its last option.

A Remote that got the changes has all these values already, today as well: a change never took one away. A Remote that has just started, or
missed the change, sees them for the first time. The SDK can only withdraw a value as `null`, and not forget it. EB-1.

### D3. The colour temperatures of the lights are kept next to the entities

A command needs the range of its light, and a range can change. Since the SDK keeps the first handler of an entity, a range in the
handler would be the one of the first list. `Commands` has the ranges by entity identifier: set with each state of the light, removed
with the entity.

### D4. A mode with a temperature is two calls

`set_hvac_mode` with the mode, then `set_temperature`. Checked on a Home Assistant 2026.12.2 server, with an entity that does not exist:
`set_hvac_mode` with a temperature is refused with 400, and both calls alone are accepted. The temperature is taken with
the modes `HEAT` and `COOL`, for which the Integration API offers it; with another mode only the mode is set.

- Alternative: `set_temperature` with the mode in one call, which Home Assistant accepts as well. It is up to each climate integration of Home
  Assistant whether it then sets the mode. EB-3.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Ranges of lights | One for each light with a range, 8 bytes and its identifier | — |
| The options of a select | None, as today (D-SL-5) | — |

## Failure Mode Analysis

- [A light reports a colour that cannot be used] → As today: left out when the states are read, and a change is not reported. A
  warning names the light.
- [A climate device in a mode without a counterpart, such as `dry`] → As today, it is offered without a state, and a change has none
  (D-CM-8). The entity states then have the last state, such as `COOL`, and `UNKNOWN` after an interrupted connection if there was none. Today
  they have no state.
- [A climate device changes what it supports with its mode or its availability] → A Remote is told at once. Unavailable, it has no
  current temperature and so no feature for it. In `heat_cool`, Home Assistant can drop the single target temperature. EB-2.
- [The connection ends between the two calls of D4] → The mode is set and the temperature is not. The command is answered with 503.
- [Home Assistant works on both calls of D4 at the same time] → The temperature can arrive at the device before the mode. EB-3.
- [Home Assistant gives an option of a select that is no text] → It is left out. Home Assistant gives texts only (D-SL-4).
- [A cover with the state `on` or `off`] → It cannot be converted and is left out. Home Assistant has no such cover (D-CV-4).

## Compared with the released driver

- **Generated entities.** Both drivers ran next to each other, each with its own simulated Home Assistant that had the same 2,000 entities of
  these types, then four rounds of changes to all of them, and that with four seeds: about 47,000 comparisons of what a Remote has
  after the messages. No attribute differed, with whole numbers and decimals taken as equal. The definitions differed only in the empty list of
  features of a select.
- **Not in that comparison**: the attributes a Remote gets after a standby (D2), `fan_mode` (EB-4), and a temperature limit on its own.
- **Commands.** About 700 commands to each driver: the same answers and calls, except the agreed differences: 501, `cycle`, and D4. Parameters of the wrong
  type were not among them: they are refused with 400 now, and a whole number written `50.0` is taken (D-LT-6).
- **A real Home Assistant** 2026.12.2 without the component, reading only: the same 209 switches, buttons, lights, covers and selects, with the
  same definitions and states. It has no climate device, and all its lights were off or unavailable.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: unit tests of the conversions, tests of every command with the simulated Remote and `fake-ha`, and the comparison above.
Device checks (tasks, group 3) need a Remote.

## Open Questions

Each has a default that this change follows. None blocks it.

- **EB-1, an attribute that Home Assistant no longer gives.** Agreed was `null` (ADR 0003, plan section 5.1). Default: left out, as today, since `null`
  gives wrong values on a Remote (D2). The entity states then have old values next to the current ones, such as a colour next to a colour
  temperature. Alternatives: a Remote reads `null` as "no value" for every entity type first, then the driver
  withdraws the attribute; or the SDK gets a way to forget a value without sending `null`.
- **EB-2, features and options of a climate device that follow its mode or its availability.** Example: `current_temperature` is offered while the thermostat gives a temperature (D-CM-7). Since a changed definition is now
  told at once, the feature goes when the thermostat becomes unavailable, and comes back later. Today that happens only if a Remote reads
  the available entities at such a moment. The same holds for the target temperature, its range and its step, if Home Assistant changes
  them with the mode. Default: told at once, by ADR 0003. Alternative: an exception for climate devices.
- **EB-3, a mode with a temperature** (D4): two calls, or one call of `set_temperature` with both? Default: two calls.
  Home Assistant can work on both at the same time: a device that takes no temperature while it is off can then refuse it, and the Remote has got 200 already.
- **EB-4, the attribute `fan_mode`**, and `target_temperature_high` and `target_temperature_low` (D-CM-9). The released driver sends them, although no feature offers them (D-CM-1). The Integration API marks them as planned, and
  the SDK does not have them. Default: no longer sent.
