# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-23
- Reviewer: integration-home-assistant maintainers (drafted with Claude)
- Change: baseline-driver

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the living specs describe the product, not an implementation, in terms a user, a Remote or Home Assistant can observe.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.

## Notes

- Decisions about single behaviours are in `dispositions.md`. One that binds future changes becomes an ADR in the change that implements it.
- The decision to move the driver to the Rust integration SDK is not part of this change; it is recorded as an ADR when that work starts.
