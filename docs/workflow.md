# Development workflow — plan first, then implement

This project runs a **spec-driven** workflow on [OpenSpec](https://openspec.dev): no non-trivial
change is implemented before it is written down as a _change_ that agents (and humans) build
_against_, and the durable decisions made along the way are captured as
[Architecture Decision Records (ADRs)](adr/README.md). This page is the high-level flow; the
mechanics live in [openspec/README.md](../openspec/README.md). The decision to adopt it is
[ADR 0001](adr/0001-adopt-openspec.md).

## The flow

```mermaid
flowchart TD
    T(["Trigger: GitHub issue, feature request, review finding"]) --> SMALL{"Trivial?"}
    SMALL -->|"Yes: typo, simple fix"| PR["Fix, CHANGELOG entry, PR"]
    SMALL -->|"No"| PROP["Propose a change (/openspec-propose)"]
    PROP --> ART["Fill artifacts<br/>proposal → specs → design → adr → tasks"]
    ART --> IMPL["Apply in phases<br/>gates green"]
    IMPL --> ARCH["Archive after the merge (/openspec-archive-change)<br/>deltas merge into openspec/specs/"]
    ART -. "durable decisions" .-> ADR["Record as ADRs<br/>docs/adr/NNNN"]
    IMPL -. "durable decisions" .-> ADR
```

## What is a change

A **change** under `openspec/changes/` is the plan for one piece of work:

- `proposal.md` — why, what changes, which capabilities are new or modified, impact, new
  dependencies with their licenses, and what it means for an existing installation.
- `specs/<capability>/spec.md` — the behavioural delta (`ADDED` / `MODIFIED` / `REMOVED`
  requirements with WHEN/THEN scenarios) against the living specs in `openspec/specs/`.
- `design.md` — how: Current State Analysis against a named commit, decisions with alternatives,
  the bounds it introduces, a Failure Mode Analysis where the change touches a risky surface
  (the Home Assistant connection, authentication and tokens, standby, the setup flow, the
  configuration directory, voice audio, shutdown), and the verification target.
- `adr.md` — the ADR review manifest: which in-force ADRs were read, which new ADRs were written.
- `tasks.md` — the phased checklist that `/openspec-apply-change` works through, including the
  unit tests, the device checks and the `CHANGELOG.md` entry.

`openspec/config.yaml` injects the project conventions into every artifact, so an author does not
have to remember them.

A **trivial** fix (a typo, a one-line guard, a doc correction, a dependency update) does not need
a change: fix it, add the `CHANGELOG.md` entry if users notice it, open the PR. When in doubt, the
question "would a reviewer want to see the intended behaviour written down before reading the
diff?" decides.

## The living specs

`openspec/specs/` describes what the driver _does_, one capability per folder, in terms a user, a
Remote or Home Assistant can observe. It does not name a programming language. You do not
hand-edit it; it grows and changes when a change is archived.

## Applying a change

- Complete the artifacts, then **apply** — work the `tasks.md` checklist. Every pull request passes
  the gates CI runs.
- Deviations found while implementing are fed **back into the change's artifacts** in the same PR,
  not silently coded around.
- A change is **archived after its pull request has merged**, not in that pull request: archiving
  merges its spec deltas into `openspec/specs/` and moves the folder to `openspec/changes/archive/`,
  which would claim behaviour that has not been merged.
- A **device check** that is still open does not hold up the archive. It moves to a list with its result, and the
  tasks of the change name it as a plain bullet under "Workflow follow-up", never as done. For the move to the SDK
  the list is [DEVICE-CHECKS.md](sdk-migration/DEVICE-CHECKS.md), and gate G2 needs a result for each. A check that
  fails leads to a fix or a new change; the archived one stays as it is.
- `CHANGELOG.md` stays the user-facing record of every release; the archived change is the
  engineering record.

## Recording decisions (ADRs)

Durable decisions are captured as **Architecture Decision Records** in [docs/adr/](adr/README.md) —
one short file per decision (Context / Decision / Consequences).

| What it is                                                 | Where it goes                         |
| ---------------------------------------------------------- | ------------------------------------- |
| Behaviour a user, a Remote or Home Assistant can observe   | a spec delta, then `openspec/specs/`  |
| How one change is built, with the alternatives weighed     | the change's `design.md`              |
| A decision that binds future changes                       | a new ADR in `docs/adr/`              |
| A convention every artifact has to follow                  | `openspec/config.yaml`                |
| What a user notices in a release                           | `CHANGELOG.md`                        |

Until the first stable release of the driver on the Rust integration SDK, an accepted ADR that no
longer fits is **amended in place**, with an `Amended` row in its header. After that release ADRs
are **immutable** — a changed mind is a _new_ ADR whose `Supersedes:` field names the old one.

## The move to the Rust integration SDK

The driver moves from its own implementation of the Integration API to the Rust integration SDK
([ADR 0002](adr/0002-move-the-driver-to-the-rust-integration-sdk.md)). The roadmap is
[docs/sdk-migration/PLAN.md](sdk-migration/PLAN.md).

- **`main` is the released driver.** It gets fixes and patch releases. The living specs on
  `main` state what it does.
- **The move happens on the long-lived branch `sdk-migration`.** Each step is an OpenSpec change
  with deltas against the living specs: a pull request with the plan of the change, then pull
  requests with its implementation, both into that branch. A change is archived there after its
  implementation has merged.
- `main` is merged into `sdk-migration` regularly. Until the implementation of the first change,
  `sdk-workspace`, starts, the branch is rebased on `main` instead. A fix on `main` in code that
  the move rewrites is made again on the branch, and the plan lists it.
- The branch reaches `main` at the cutover, with its specs, ADRs and code.

## Tooling

**Reading needs nothing** — it is all Markdown. **Authoring** needs Node 22.20+ and the OpenSpec
CLI (`npx @fission-ai/openspec@2.4.1`). `openspec init --tools <tool> --scope project` installs the
skills for the AI coding tool you use: `/openspec-propose`, `/openspec-apply-change`,
`/openspec-archive-change` and the `/openspec` router. The generated files are not tracked. See
[openspec/README.md](../openspec/README.md).

Every coding agent reads [AGENTS.md](../AGENTS.md) in the repository root.
