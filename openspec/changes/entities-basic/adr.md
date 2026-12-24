# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: entities-basic (M7a)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - features and options are part of what a user has set up: compared with the released driver.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - items 5, 6 and 7 are implemented for four types. **Item 6 is amended**: an attribute without a value is left out and not withdrawn (question EB-1). Item 2: the ranges of the lights are kept for the commands; they are no definitions.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - not affected.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - item 4: the handlers find the client of the moment.

## Repository-Level ADRs Created

None.
