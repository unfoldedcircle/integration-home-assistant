# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: setup-flow (M8)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - the stored configuration and the identity in `driver.json` do not change.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - the entities belong to the hub, which stays over a change of the settings.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - pre-releases can be built after this change.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - item 5: the owner of a client makes the next one. The check of a setup is a client of its own.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - items 1, 3 and 5. The supervisor stays the only one that connects for the entities; the setup gives it new settings, and the new reconnect delays with `set_policy`.

## Repository-Level ADRs Created

None. The decisions concern this change only.
