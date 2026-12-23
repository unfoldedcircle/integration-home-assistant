# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-23
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: ha-simulation (M2)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - Tokio for new crates; the driver of today as the reference in `crates/legacy`. Actix is used here only to run that driver in a test.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - its open question on a failed first attempt at a wake-up can be reproduced with the faults of this change.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected: nothing of this change is in a release.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.

## Notes

The decisions of `design.md` are about test tooling.
