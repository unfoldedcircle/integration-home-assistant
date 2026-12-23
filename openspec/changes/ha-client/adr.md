# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-23
- Reviewer: integration-home-assistant maintainers (prepared by Claude)
- Change: ha-client (M3)

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - this change follows the workflow.
- docs/adr/0002-move-the-driver-to-the-rust-integration-sdk.md - item 3 is implemented here: the client as a crate of its own on Tokio, one task for a connection, channels between tasks, no dependency on the SDK. Item 7: the gaps of the transport are open questions, not worked around.
- docs/adr/0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md - not implemented here. Its items shape the client: the states are read again after each connect (item 1), the driver disconnects when no Remote is awake (item 4), a service call is not waited for (item 5), every state change is passed on (item 7).
- docs/adr/0004-the-release-is-a-glibc-executable-built-on-debian-12.md - not affected. The client uses `rustls` with `aws-lc-rs`, as the release does.

## Repository-Level ADRs Created

- docs/adr/0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md - the client crate: a protocol core without I/O, a thin Tokio layer on `ucr-ws-client`, one connection for a client, bounded queues with backpressure.

## Notes

ADR 0005 is accepted with this plan. Its item 5, a client that does not reconnect, is the decision HC-1 of
`design.md`.
No in-force ADR is revisited.
