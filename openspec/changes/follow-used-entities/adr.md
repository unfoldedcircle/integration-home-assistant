# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-27
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: follow-used-entities

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - what the SDK does not provide is asked of it, and is a gate.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - amended, see below. The registry stays the only list of entities; the driver keeps the last states of the followed entities only to read a change.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - the subscription, its kept states and the reader of the short form are in the core, without I/O.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - amended, see below. A connection still ends in standby. What is kept between connections is the display information and the pipelines (item 3).
- docs/adr/0007-the-client-does-not-ask-for-coalesced-messages.md (pull request #229) - this change is the one it names for lowering the traffic.

## Repository-Level ADRs Created

- None: no new record. docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md is amended in place in items 1 and 4, with an `Amended` row: the used entities after each connect, the whole list when a Remote asks for it. docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md is amended in place in item 2: the connect function reports "connected" when Home Assistant has accepted the token.

## Notes

ADR 0003 item 7 says that state changes are not filtered in the driver. That stays true: Home Assistant filters them.
