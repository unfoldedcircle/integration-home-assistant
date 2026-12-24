# Design

## Context

### Current State Analysis

Measured against the implementation of `entities-values`; line numbers are those of `crates/legacy/src`.

- **The entity** (`client/entity/remote.rs:32-64`): three fixed features, no options, the state of a switch.
- **The commands** (`client/service/remote.rs:11-85`): three power services, and `send_command` for one command or a list. `repeat`, `delay` and `hold` are sent as
  `num_repeats`, `delay_secs` and `hold_secs` if the command has them as whole numbers, and left out otherwise. The seconds are calculated with single precision.

### What the SDK provides

A typed entity. `Send` and `SendSequence` have `repeat` as a number from 1 to 100, `hold` as a time up to 10 seconds, 0 if the command has none, and `delay` as a time or
nothing. A command `stop_send` reaches the handler of an entity without press-and-hold as well. Nothing is missing.

## Goals / Non-Goals

**Goals**: Home Assistant gets the same service call for every command a Remote sends today.

**Non-Goals**: a `device` in the service data (D-RM-1), activities (D-RM-3), press-and-hold (D-RM-5).

## Decisions

### D1. `num_repeats` 1 and `hold_secs` 0 are left out

The SDK does not say whether a command had them. They are the defaults Home Assistant fills in for a missing value
(`homeassistant/components/remote/services.py`), so a call has the same effect with and without them. Left out, a command without
parameters gives exactly the call of today. That is the usual command.

- Alternative: always send them, as the migration plan had it. Rejected: every call would differ from today.

### D2. A command of white space is refused by the driver

The SDK takes every text. The check of today stays: a command that is empty or only white space is answered with 400. The commands of a sequence are passed on
unchecked, as today (D-RM-7).

### Bounds

None of its own: a command is one message, of at most the size the SDK takes.

## Failure Mode Analysis

- [Home Assistant refuses the call, such as an infrared sender that needs a device] → As today: logged, and the Remote is not told (D-HA-4, D-RM-1).
- [A sequence that takes long] → As today: the driver does not wait for the result.
- [A state other than on, off, unavailable and unknown] → The remote is left out, as a switch.
- [`stop_send`] → 501. The feature press-and-hold is not offered, so a Remote does not send it.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: unit tests, tests with the simulated Remote and `fake-ha`, and both drivers side by side with generated remotes and commands.

### Results

Both drivers side by side with 400 generated remotes, on 2026-12-24: 2,590 comparisons of definitions and states, no difference. Of 17 different commands, 10 gave the
same answer and the same call. The others are the differences named here: `repeat` 0 and 1 (D1), a `repeat` that is a text, a sequence without entries, the
rounding noise of 100 milliseconds, `stop_send` and an unknown command.

## Open Questions

None. The differences are those agreed with D-RM-6 and in section 5.1 of the migration plan.
