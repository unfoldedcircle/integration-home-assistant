# Proposal

## Why

The driver on the SDK has every function of the released one, but not yet what surrounds them: the specification still describes the start, the network and the log of the driver of today, the two test tools exist only for it, and the README explains neither the new environment variables nor what is gone. This change (M10 of the [migration plan](../../../docs/sdk-migration/PLAN.md)) closes that, with the dispositions D-DR-5 to D-DR-19 and D-PK-3, D-PK-5 and D-PK-13. After it, only the cutover is left.

## What Changes

- **The runtime is that of the SDK**, as decided with the baseline: heartbeat, limits, log, message tracing without secrets, shutdown, advertisement. The driver has this already; the specification follows.
- **An external driver can require a token of every Remote**, with an environment variable (D-DR-11).
- **BREAKING for an external driver**: no secure listener (D-DR-8), and `UC_INTEGRATION_INTERFACE` takes an IP address only.
- **`ha-test` and `voice-command` become a crate of their own** on the new driver, with the same names, options and archives, for Linux and Windows.
- **Pre-releases hold the test tools.**
- **README, the README of the container image and CONTRIBUTING** describe the driver on the SDK.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `driver-runtime`: start, listener, advertisement, log and tracing as above.
- `packaging-release`: one library for the advertisement, the test tools, the port of the image.

This change is archived after `sdk-workspace`, whose requirement on pre-releases it changes.

## Impact

**Integration API.** No change of a message. `authentication` has the name and the versions of the driver as data.

**Home Assistant.** None.

**Stored data and upgrades.** None. The variables the Remote sets keep their meaning.

**Dependencies.** The SDK is updated to `8720b13`, for the variable of the token. The crate of the tools takes `clap` (MIT or Apache-2.0) and `hound` (Apache-2.0), which the tools of today use, and the test client of the SDK. The driver gets none. RR-2.
