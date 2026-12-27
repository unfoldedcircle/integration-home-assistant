# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: entities-values (M7b)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - device classes and options are part of what a user has set up.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - items 5 to 8. Item 2: the display information and the numbers for the commands are no definitions. Item 6 as amended by `entities-basic`: a unit Home Assistant no longer gives is left out; the value of a sensor without one is `null`, as today.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - `request` is not awaited where the events are read.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - item 3: the reading ends with the connection. The display information stays while the driver keeps trying.

## Repository-Level ADRs Created

None.
