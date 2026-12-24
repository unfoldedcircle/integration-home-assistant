# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: runtime-and-release (M10)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - server, advertisement and log are those of the SDK; the tools leave `crates/legacy` before it is removed.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - `ha-test` asks the registry for the states, as a Remote does.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - the driver is built as decided there. The tools are not part of the image or the firmware and are built on the runners.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - no effect.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - the tools connect as a Remote makes the driver connect.

## Repository-Level ADRs Created

None. The decisions concern this change only.
