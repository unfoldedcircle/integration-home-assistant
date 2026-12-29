# Design

## Context

### Current State Analysis

Measured at `9822eca` (`sdk-migration`).

- `Volume::wanted` (`crates/intg-hass/src/entities/groups.rs:704`) calculates the level of each member from the levels before the first change. Below the loudest level it is `l * v / b`, above it
  `l + (100 - l) * (v - b) / (100 - b)`, with the level `l` of the member, the loudest `b` and the new level `v`.
- `Volume::holds` (`:730`) compares what the members report with the result of the same function. It needs no change.
- Decided with D5 of [speaker-groups](../archive/2026-12-27-speaker-groups/design.md), after the recommendation of the Integration API at that time.

## Goals / Non-Goals

**Goals:** the ratio of the members stays the same in both directions.

**Non-Goals:** another group volume than that of the loudest member; other steps.

## Decisions

### D1. One factor for all members

The level of a member is `l * v / b`, rounded, in both directions. This replaces the rule "A change" in D5 of `speaker-groups`; the rest of D5 stays.

| Before | Group volume | Until now | New |
|---|---|---|---|
| 40, 20 | 20 | 20, 10 | 20, 10 |
| 40, 20 | 80 | 80, 73 | 80, 40 |
| 40, 20 | 100 | 100, 100 | 100, 50 |
| 40, 0 | 80 | 80, 67 | 80, 0 |
| 0, 0 | 30 | 30, 30 | 30, 30 |

- **The limit of 100** needs no code: `v` is at most 100 and no member is louder than `b`.
- **From 0** there is no factor. All members get the level of the group, as until now. This happens only if all were at 0 before the first change; a group that was set to 0 comes back to its levels.

*Alternative:* the same difference for every member. Rejected: a quiet member is at 0 long before the loud one, and the balance is not the one that is heard.

## Risks / Trade-offs

- [A quiet member cannot get to 100 with the group volume] → intended; its own volume can always be changed, which is the new balance.
- [A member at 0 stays silent when the group gets louder] → intended for the same reason; the user has to raise it once.

No new bounds.

## Migration Plan

Unit tests and the tests with the simulated Remote and Home Assistant. The device check 6.2 in [DEVICE-CHECKS.md](../../../docs/sdk-migration/DEVICE-CHECKS.md) covers the group volume with players of
different levels, and is still open.
