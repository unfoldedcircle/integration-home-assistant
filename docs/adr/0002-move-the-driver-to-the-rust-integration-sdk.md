# ADR 0002 — Move the driver to the Rust integration SDK, with Tokio and without Actix

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-23                                                                   |
| **Amended**    | 2026-12-23: item 8, the release executable is linked to glibc (ADR 0004), not static musl |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Related**    | [migration plan](../sdk-migration/PLAN.md), [ADR 0001](0001-adopt-openspec.md) |

## Context

The driver implements the Integration API itself: a WebSocket server, the sessions of Remotes,
the setup flow and the handling of entity requests, about 3,300 of its 18,400 lines, on Actix Web
with Actix actors. About 12,900 lines are the Home Assistant side: the WebSocket client, also
an Actix actor, and the conversion of entities and commands.

Unfolded Circle now has a Rust SDK for integration drivers,
[integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk) (`ucr-integration`),
built on Tokio. It implements the Integration API once for all drivers: the server,
authentication, the entity registry with subscriptions and standby, the setup flow, voice
sessions, media browsing, advertisement, logging and a test client. integration-androidtv is
built on it. At the time of this decision the SDK is unreleased (0.1.0) and its API still
changes.

The baseline of the driver ([openspec/specs/](../../openspec/specs/), 19 capabilities) found
defects that sit in the driver's own Integration API code and that the SDK does not have: entity
requests that are never answered, changes that are lost during standby, a setup that never checks
its input, a driver that stays unusable after a setup that timed out. It also found what the SDK
lacks for this driver, above all that the entities of this driver are those of a Home Assistant
server and not a list the driver has.

## Decision

Move the driver to **`ucr-integration`**, with **Tokio** as the only runtime. **Actix is not
used** in the released driver after the move.

1. **The living specs are the contract.** The move is planned as OpenSpec changes with deltas
   against the baseline. A difference in behaviour is a delta in a change, decided in a
   disposition of the baseline or in that change. Nothing changes silently.
2. **An existing installation keeps working without a new setup**: the same entity identifiers,
   the stored settings read as they are, the same driver identifier.
3. **The Home Assistant client becomes a crate of its own**, on Tokio, without a dependency on
   the SDK: one task owns a connection, and tasks talk through channels. No re-created actor
   framework and no shared state behind locks.
4. **The repository becomes a Cargo workspace**: the driver, the Home Assistant client, a
   simulated Home Assistant for tests, and the command-line tools.
5. **The driver of today stays in the workspace as the reference until the cutover.** It keeps
   building, a merge of `main` reaches it, and the same scenarios run against both drivers.
6. **The work happens on the long-lived branch `sdk-migration`.** `main` stays the release
   branch for patch releases. `main` is merged into the branch regularly; the branch is merged
   into `main` at the cutover.
7. **The SDK is a pinned revision** while it is unreleased, raised deliberately. Where the SDK
   does not fit, the answer is an issue or a change in the SDK, or a decision of the maintainers.
   Never a workaround in the driver. The final release waits for a released SDK.
8. **The project setup follows integration-androidtv**: workspace lints, `tracing`, one crypto
   provider, `cargo deny`, the version in the manifest. The release executable is the exception:
   it is linked to glibc ([ADR 0004](0004-the-release-is-a-glibc-executable-built-on-debian-12.md)).

Alternatives considered:

- **Keep the own Integration API implementation.** Rejected: every driver then fixes the same
  defects again, and new versions of the API have to be implemented twice.
- **The SDK with a bridge to the Actix client actor.** Rejected: an Actix system next to the
  runtime of the SDK means two sets of runtime conventions, and a Tokio WebSocket client exists.
- **Convert the driver in place, module by module.** Rejected: the Actix controller and the
  client talk through actor messages, so each converted module needs glue to a part that is
  about to be removed.
- **Wait for a released SDK.** Rejected: the client, the workspace and the simulated Home
  Assistant do not depend on it, and this driver is the case that shows what the SDK lacks while
  it can still change.

## Consequences

**Positive**

- About 3,300 lines of Integration API code and three of four actors leave the driver.
- The defects of the baseline that sit in that code are fixed by the move.
- The driver shares runtime, logging, setup flow, texts in every language of the Remote and test
  tooling with the other SDK drivers.
- The Home Assistant client can be tested without a Remote, and the driver without Home
  Assistant.

**Negative / costs**

- Two drivers in the tree until the cutover, and a branch that has to follow `main`. A fix on
  `main` in code that the move rewrites has to be made again on the branch.
- The SDK does not fit the entity model of this driver yet. The move depends on changes in the
  SDK, listed in the [migration plan](../sdk-migration/PLAN.md).
- The conversion of entities and commands, the best tested part of the driver, is rewritten for
  the typed entities of the SDK. Its tests are carried over as the reference.
- Behaviour a Remote can observe changes where the maintainers decided to follow the SDK: the
  device state, who gets a change, what a request is answered while Home Assistant cannot be
  reached. Each is a delta in a change.
