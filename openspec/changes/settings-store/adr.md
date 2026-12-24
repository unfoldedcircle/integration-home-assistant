# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: settings-store (M4)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - the stored configuration and the driver identifier are a compatibility contract: implemented here for the configuration, with the configuration store of the SDK.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - item 4: `disconnect_in_standby` has no effect. It is read and stored again, so that the released driver finds it.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - the client reads no file and no variable; its owner does, here.

## Repository-Level ADRs Created

None: the decisions of this change bind only the settings, and the living spec states what lasts.
