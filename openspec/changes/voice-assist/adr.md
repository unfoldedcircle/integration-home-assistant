# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: voice-assist (M9)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - the entity identifier `assist` does not change.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - the voice assistant is one more entity of the hub, given with the same lists.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - no effect.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - a run is a subscription of the client, and its audio a binary message; the client knows nothing of voice.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - item 3: the pipelines read last live as long as a series of connections. A session waits for a connection, but never makes one.

## Repository-Level ADRs Created

None. The decisions concern this change only.
