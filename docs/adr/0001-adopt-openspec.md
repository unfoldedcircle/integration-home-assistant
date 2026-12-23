# ADR 0001 — Adopt OpenSpec (`spec-driven-with-adr`) as the spec-driven workflow

|                |                                                                                    |
| -------------- | ---------------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                           |
| **Supersedes** | — (none)                                                                           |
| **Date**       | 2026-12-23                                                                         |
| **Deciders**   | integration-home-assistant maintainers                                             |
| **Related**    | [docs/workflow.md](../workflow.md), [openspec/README.md](../../openspec/README.md) |

## Context

What the driver does is described by its code, the README, the changelog and the history of its
issues and pull requests. The repository has no specification of its behaviour and no record of
its design decisions.

The driver is planned to move from its own implementation of the Integration API to the Rust
integration SDK [integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk).
Such a move needs the behaviour of the released driver written down independently of its code, so
the result can be checked against it and every intended difference is visible. Existing
installations must keep working after it: entity identifiers, the stored configuration and the
driver's identity must not change by accident.

integration-rust-sdk and integration-androidtv already plan their work with OpenSpec and the
`spec-driven-with-adr` schema, so maintainers and agents know the workflow.

## Decision

Adopt **OpenSpec** with the **`spec-driven-with-adr`** schema, set up as in integration-rust-sdk.

1. **Behaviour lives in `openspec/`.** A unit of work is a _change_,
   `openspec/changes/<kebab-slug>/`, with `proposal.md`, `specs/<capability>/spec.md`, `design.md`,
   `adr.md` and `tasks.md`. Once its pull request has merged, the change is archived, which merges
   its requirements into the living specs under `openspec/specs/`.
2. **The living specs describe the product, not an implementation.** They are written in terms a
   user, a Remote or Home Assistant can observe, and hold for the driver however it is built.
3. **The schema is a copy** of the one in integration-rust-sdk,
   `openspec/schemas/spec-driven-with-adr/`. It is not edited here; a new version is taken over
   from there.
4. **The CLI version is pinned** to the version integration-rust-sdk pins, 2.4.1 at adoption.
   Every command names it and a workflow checks that.
5. **Project conventions are in `openspec/config.yaml`**, which the CLI injects into every
   artifact.
6. **Durable decisions are ADRs** at `docs/adr/NNNN-kebab-title.md`. Until the first stable
   release of the driver on the SDK, an accepted ADR is amended in place, with an `Amended` row in
   its header. After that release ADRs are immutable: a decision is revisited by a new ADR whose
   `Supersedes` field names the old one.

Alternatives considered:

- **No specification, as before.** Rejected: the move to the SDK would be checked against the
  code it replaces, and a difference in behaviour would only show up at a user.
- **The built-in `spec-driven` schema.** Rejected: it has no ADR step, and the move to the SDK
  makes several decisions that must outlive the change that made them.
- **An own copy of the schema with local edits.** Rejected: two copies that drift apart. Project
  specifics go into `config.yaml`.

## Consequences

**Positive**

- One home for behaviour (`openspec/specs/`), one for work in flight (`openspec/changes/`), one
  for decisions (`docs/adr/`).
- The same workflow, schema and CLI version as integration-rust-sdk.
- The move to the SDK gets a baseline to be measured against, and `openspec validate --strict`
  checks the structure in CI.

**Negative / costs**

- Authoring needs Node 22.20 or newer and the OpenSpec CLI. Reading needs nothing.
- Each developer installs the skills for their own coding agent
  (`openspec init --tools <tool>`); they are not tracked.
- The schema copy and the pinned version follow integration-rust-sdk by hand.
- Five artifacts are more than a trivial fix needs. A trivial fix needs no change, and a small
  change keeps `design.md` and `adr.md` short.
