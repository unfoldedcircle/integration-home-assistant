# Proposal

## Why

The driver on the SDK reads the settings of the released driver and connects with them, but has no setup: a new user cannot enter an address and a token, and nobody can change them. This change (M8 of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) adds it. The setup of today has defects the maintainers decided to fix with the move (D-DS-2 to D-DS-10).

## What Changes

- **The setup is a flow of the SDK**, with the introduction page and the checkbox `expert` of today (D-DS-6).
- **The address and the token are checked** before they are stored: the driver connects to Home Assistant with them. When that fails, the page is shown again with the reason (D-DS-2, D-DS-4), and with a checkbox to save the settings without a connection.
- **The expert page follows the address page** instead of replacing it (D-DS-3). It loses `disconnect_in_standby` and `reconnect.attempts`, which have no effect any more (EM-9, D-CL-8).
- **An entered value out of range is shown as an error** instead of being ignored, and a stored value above the range is capped (D-DS-5).
- **A heartbeat interval of 0 turns the heartbeat off** for good, not only until the next start.
- **A configured driver stays configured** however a setup ends (D-DS-8, D-DS-9), and a setup ends with the connection of its Remote (D-DS-10).
- **Texts in the 15 languages of the SDK's setup pages**, from catalogs (D-DS-7). A Remote gets them in its language and in English.
- With this change the driver can be used. The changelog gets its entries for everything since M4.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `driver-setup`: the points above.
- `driver-configuration`: what a user sees when the settings cannot be stored, the limits of stored values, and the heartbeat interval 0.

## Impact

**Integration API.** The identifiers of the fields stay: `expert`, `url`, `token` and those of the expert page.

**Home Assistant WebSocket API.** One more connection for each check: it authenticates, and is closed when it is usable.

**Stored data and upgrades.** The format of the stored file does not change. An installed driver needs no new setup. Two stored values act differently after an update: a heartbeat interval of 0, which was replaced by the default, and a value above the limits.

**Dependencies.** None new. The SDK is updated to `dc29673` or later, for `SupervisorHandle::set_policy`. Two points need a change of the SDK first: the language of the texts (SF-8) and an invalid `UC_SETUP_TIMEOUT` (SF-6).
