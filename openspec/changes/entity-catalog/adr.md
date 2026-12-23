# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: entity-catalog (M6)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - entity identifiers are a compatibility contract: compared with the released driver.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - implemented here: items 1, 2, 3, 5, 6, 7 and 8. Item 2: the driver keeps handles to remove an entity, and no definitions.
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected.
- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - items 3 and 8: the removed entity is one more event of the client, in its order.
- docs/adr/0006-the-supervisor-of-the-sdk-runs-the-home-assistant-connection.md - item 3: the catalog lives in the connect function and ends with it. What is kept between connections is the name of the Remote and the entities it uses. Item 4: the handlers find the client of the moment.

## Repository-Level ADRs Created

None: ADR 0003 has the decisions that last.
