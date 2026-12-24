# Proposal

## Why

The media player is the last entity type but the voice assistant that the driver on the SDK does not offer. This change (M7d of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) adds it, with browsing and searching media.

## What Changes

- **Media players** with the features, attributes and commands of today, and the time of the media position on the clock of the driver's host.
- **Browsing and searching** through the media browser of the SDK, with the requests to Home Assistant and the leaving out of today.
- What the SDK does differently, as agreed (D-MP-5, D-MP-13, D-MB-3, D-MB-4, D-MB-7, D-MB-13 and section 5.1 of the migration plan): position and duration in whole
  seconds, only the parameter `action` of `play_media`, 501 for a command without a service, 408 for a timeout while browsing, and `limit` as the number of
  items returned.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-player-entity`, `media-browsing`: the differences above, and the defaults of the open questions MP-1 to MP-6 in the design.
- `entity-catalog`: the features of a media player are an exception to telling every changed definition at once (MP-1).

## Impact

**Integration API, stored data.** Identifier, type, device class and features are those of the released driver, to be compared side by side.

**Home Assistant WebSocket API.** The same service calls and requests.

**Dependencies.** `time` (MIT OR Apache-2.0) becomes a direct dependency of `intg-hass`. It is in the workspace already, for `ha-client`.
