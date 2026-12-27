# Architecture Decision Records

An **ADR** records _one_ architectural or engineering decision, its context, and its consequences —
so the reasoning survives the people who were in the room. When a future reader asks "why on earth
did we do it this way?", the answer is an ADR, not tribal memory.

These are the project's **durable** decisions. They sit outside `openspec/` on purpose: a change is
transient (it archives), a decision is not. The OpenSpec `spec-driven-with-adr` schema writes and
reviews them here — its `adr` step walks the `Supersedes:` links before each change's design to know
what is currently in force. See [docs/workflow.md](../workflow.md) and
[openspec/README.md](../../openspec/README.md).

## Conventions

- **Path & naming:** `docs/adr/NNNN-short-kebab-slug.md`, `NNNN` zero-padded, monotonic, never
  reused and never renamed after merge (they get linked).
- **One decision per record.** If it needs two decisions, it needs two ADRs.
- **Format:** title, a small status/date/supersedes header table, then Context / Decision /
  Consequences.
- **Amended in place until the first stable release on the SDK.** The driver is planned to move to
  the Rust integration SDK. Until the first stable release of the driver on the SDK, an accepted
  ADR that no longer fits is changed in place, and its header gets an `Amended` row with the date
  and what changed. That keeps one clean set of decisions for that release.
- **Immutable after that release.** From then on, don't edit a decided ADR's substance — record a
  **new** ADR whose `Status` is "accepted, supersedes ADR-NNNN" and whose `Supersedes:` field names
  the prior one; leave the old file frozen. ADRs are history.
- **Keep it short.** An ADR is 10–20 minutes of writing. If it is taking an afternoon, it is
  probably a change, not an ADR.

## Index

| ADR                            | Title                                                               | Status   |
| ------------------------------ | ------------------------------------------------------------------- | -------- |
| [0001](0001-adopt-openspec.md) | Adopt OpenSpec (`spec-driven-with-adr`) as the spec-driven workflow | Accepted |
| [0002](0002-move-the-driver-to-the-rust-integration-sdk.md) | Move the driver to the Rust integration SDK, with Tokio and without Actix | Accepted |
| [0003](0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md) | The Home Assistant entities are mirrored in the SDK's registry, typed, in one device | Accepted |
| [0004](0004-the-release-is-a-glibc-executable-built-on-debian-12.md) | The release is a glibc executable built on Debian 12, and the container image has no shell | Accepted |
| [0005](0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md) | The Home Assistant client is a crate with a protocol core without I/O | Accepted |
| [0006](0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md) | The supervisor of the SDK runs the Home Assistant connection | Accepted |
| [0007](0007-the-client-does-not-ask-for-coalesced-messages.md) | The client does not ask Home Assistant for coalesced messages | Accepted |
