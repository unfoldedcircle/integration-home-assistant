# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-26
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: speaker-groups

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - the change is made on the SDK and not in the driver of today. The SDK is pinned to a revision.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - the entities stay the only list of what is offered. What is followed for a group is not offered by that. A command is answered once it is sent; that holds for the first call of a group command.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - the client needs no change: requests and subscriptions of any type are there.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - the subscription belongs to a connection, and what is known of the groups is kept from one to the next.

## Repository-Level ADRs Created

None.
