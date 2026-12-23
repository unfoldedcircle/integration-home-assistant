# Repository Guidelines for Agents

Project-specific guidance for AI agents and human developers working on the Home Assistant
integration driver for the Unfolded Circle Remote Two/3.
Also read [README.md](README.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## State of the project

- **`main`** is the released driver and the release branch. Patch releases are made from it.
- The repository is a Cargo workspace. `crates/legacy` is the released driver, moved unchanged: the
  reference until the cutover, not changed on `sdk-migration` except by merges of `main`. It
  implements the Integration API itself (`src/server`, `src/controller`) and talks to Home Assistant
  over its WebSocket API (`src/client`).
- The driver moves to the Rust integration SDK
  [`ucr-integration`](https://github.com/unfoldedcircle/integration-rust-sdk), with Tokio and
  without Actix ([ADR 0002](docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md),
  [migration plan](docs/sdk-migration/PLAN.md)). The work happens on the long-lived branch
  **`sdk-migration`**, as OpenSpec changes with deltas against the living specs.
- The living specs in [`openspec/specs/`](openspec/specs/) state what the driver does.
- An upgrade must not cost a user their setup: entity identifiers, the stored configuration and
  the identity in `driver.json` are a compatibility contract.

## Rules & Boundaries

### Always

- Keep changes small, focused, and traceable to a single feature, bug, or explicit request.
- Match the existing code style and follow Rust best practices.
- Run the formatting check, clippy and the tests before opening a pull request
  ([CONTRIBUTING.md](CONTRIBUTING.md)).
- Add the MPL-2.0 copyright header to every new source file.

### Ask First

- New dependencies. Name the license.
- Large refactors and cross-cutting changes.
- Anything the SDK does not support: ask, do not work around it.

### Never

- Dependencies with a license that is incompatible with shipping on the Remote (GPL and similar).
- Forked libraries in the tree.
- Edit an accepted ADR after the first stable release of the driver on the SDK; from then on
  supersede it with a new one. Until that release an ADR is amended in place
  ([docs/adr/README.md](docs/adr/README.md)).
- Session links or session IDs of a coding agent in commit messages, pull requests or comments.
  This is a public repository.
- Secrets in logs: Home Assistant access tokens, values of setup fields, certificates and private
  keys.

## Specification workflow

Non-trivial work is planned as an **OpenSpec change** under
[`openspec/changes/<slug>/`](openspec/README.md) before it is implemented. Read
[docs/workflow.md](docs/workflow.md) before creating one.

- **Implementing a change:** read its `proposal.md`, `design.md`, `specs/**/spec.md`, `adr.md` and
  `tasks.md` in full first, and the ADRs in [docs/adr/](docs/adr/README.md). Work through `tasks.md`
  in order and do not exceed its scope. Re-verify every `file:line` reference in `design.md`
  against the current source.
- **Blocked?** If an Open Question in `design.md` blocks you, or an approval a task needs is
  missing, stop and surface it. Fix the change's artifacts in the same pull request instead of
  coding around them.
- **Do not archive a change in its implementation pull request.** Archiving happens after the
  merge: it merges the requirements into the living specs under `openspec/specs/`.
- **Durable decisions** become ADRs in [docs/adr/](docs/adr/README.md): amended in place until the
  first stable release of the driver on the SDK, immutable after it. Anything narrower belongs in
  the change's `design.md`.
- **Authoring needs Node 22.20+** and the pinned CLI (`npx @fission-ai/openspec@2.4.1`). The
  OpenSpec skills for a coding agent are installed per developer
  (`npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project`) and are not tracked.

`openspec/config.yaml` carries the project's conventions and the CLI injects them into every
artifact.

## Commits and releases

- Conventional Commits ([CONTRIBUTING.md](CONTRIBUTING.md)).
- A commit that an agent wrote or helped to write names the model that did the work in a
  `Co-Authored-By:` trailer: the model actually in use, not a fixed name.
- `CHANGELOG.md` gets an entry under `## Unreleased` for every user-visible change
  (Keep a Changelog).
- A release is a git tag `vX.Y.Z`, created with `tools/git-tag.py`; the build takes its version
  from the tag.
