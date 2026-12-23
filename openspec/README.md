# OpenSpec

This project plans non-trivial work with [OpenSpec](https://openspec.dev) — a lightweight,
spec-driven-development workflow for AI-assisted coding (align on _what_ and _why_ before writing
code). Project & docs: <https://openspec.dev> · <https://github.com/Fission-AI/OpenSpec>.

The setup is the same as in
[integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk/tree/main/openspec).

## What lives here

- **`changes/`** — in-flight change proposals, each a folder of artifacts
  (`proposal → specs → design → adr → tasks`). A completed change is archived into
  `changes/archive/`.
- **`specs/`** — the living, source-of-truth capability specs of the driver; archiving a change
  merges its spec deltas in. They describe the product, independent of how it is built.
- **`schemas/spec-driven-with-adr/`** — the workflow schema, a copy of the one in
  integration-rust-sdk (forked from
  [intent-driven-dev/openspec-schemas](https://github.com/intent-driven-dev/openspec-schemas)).
  Durable Architecture Decision Records live at [`docs/adr/`](../docs/adr/README.md); the rule
  for changing one is there.
- **`config.yaml`** — project context and per-artifact rules, injected into every artifact so
  authors (human or agent) share the same conventions.

## Working on it

**Reading needs nothing** — it is all Markdown. **Authoring** needs Node 22.20+ and the CLI:

```shell
npx @fission-ai/openspec@2.4.1 new change <slug>      # start a change (or /openspec-propose)
npx @fission-ai/openspec@2.4.1 status --change <slug> # which artifacts are done
npx @fission-ai/openspec@2.4.1 validate --changes --strict   # open changes, every check
npx @fission-ai/openspec@2.4.1 validate --specs --strict     # living specs
npx @fission-ai/openspec@2.4.1 archive <change>       # on completion (or /openspec-archive-change)
npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project   # skills for your AI tool (untracked)
```

New here? Start with [docs/workflow.md](../docs/workflow.md).

## Validation

`--strict` turns warnings into failures. Two of them matter when writing a requirement: its
description (the text between `### Requirement:` and its first scenario) is at most 500 characters,
and every scenario has a WHEN or GIVEN step and a THEN step. CI validates the open changes and the
living specs with `--strict`.

## Keeping the workflow schema in step

`schemas/spec-driven-with-adr/` is a copy, and the CLI reads the copy. Updating the CLI does not
update the instructions and templates in it; only the validation follows the CLI.

The CLI is pinned: every command in this repository names the same version, 2.4.1, the one
integration-rust-sdk pins. The "OpenSpec version" workflow checks on every pull request that all
commands name the same version, and fails once a week while OpenSpec has a newer release
(`python3 tools/openspec-version.py --latest` runs the same check locally).

A new release is adopted in integration-rust-sdk first, following the steps in its
`openspec/README.md`. This repository then takes over the schema copy and the version:

1. Copy `openspec/schemas/spec-driven-with-adr/` from integration-rust-sdk.
2. Change the version in every command: `python3 tools/openspec-version.py --set <new version>`.
   Regenerate your local skills with the new version as well.
3. Check the result with the new version: `schema validate spec-driven-with-adr` passes;
   `validate --changes --strict` and `validate --specs --strict` pass.
