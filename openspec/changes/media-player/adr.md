# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: media-player (M7d)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - device classes and features are part of what a user has set up.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - items 5 to 8. Item 7 says that every changed definition is told at once. It gets an exception for the features of media players, amended in this change (MP-1). Item 6 as amended by `entities-basic`: the information on the media is cleared, the rest is left out.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - the requests for media are made in the task of the browser, not where the events are read.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - item 3: the clock is kept from one connection to the next.

## Repository-Level ADRs Created

None. ADR 0003 is amended in place, which is allowed until the first stable release on the SDK.
