# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-23
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: sdk-workspace (M1)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - the workspace, the driver of today as `crates/legacy`, the pinned SDK and the project setup are items of it.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - not implemented here (M5, M6). Nothing in this change constrains it.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - implemented here: the builds, the profile, the image and the tags of pre-releases.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.

## Notes

The decisions of `design.md` are tactical: the names of the crates, the embedded metadata, the
workflow, the configuration of the dependency checks.
