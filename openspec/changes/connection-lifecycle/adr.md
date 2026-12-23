# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: connection-lifecycle (M5)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - gaps of the SDK are raised, not worked around: CL-1 and CL-5.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - items 3, 4, 8 and 9 are implemented here as far as they concern the connection: one hub, connected while a Remote is awake, 503 with a reason while nothing was loaded.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - item 5: the owner of the client makes the next connection. The owner is built here.

## Repository-Level ADRs Created

- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - who decides when to connect, and what the driver may keep between connections. It binds M6 to M9.
