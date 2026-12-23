# Proposal

## Why

The move to the Rust integration SDK (ADR 0002) needs a place to happen: a workspace in which the
driver of today stays as the reference and the new driver grows next to it, with the build ADR 0004
decided. This change (M1 of the [migration plan](../../../docs/sdk-migration/PLAN.md)) sets that up
before any driver logic depends on it, so that problems with the build, the dependencies or the SDK
show first. It also closes a trap: a tag for a pre-release on `sdk-migration` would today publish
the driver of today as a full release and as the image `latest`.

## What Changes

- **A workspace.** The driver of today moves to `crates/legacy`, unchanged. It is built and tested,
  not released.
- **A new driver crate** `crates/intg-hass` on `ucr-integration` at `ecdbc15`: it starts, answers the
  version and metadata requests, logs and stops. It has no entities, no setup flow and no
  connection to Home Assistant.
- **Rules for the workspace**: lints, one release profile, the copyright header, and dependency
  checks with `cargo deny` for licences, sources, banned crates and advisories. The list of
  third-party licences is generated and kept in the repository.
- **The release build of ADR 0004**: glibc executables built natively in Debian 12 for the Remote and
  for Linux x86-64, and a container image without a shell for x86-64 and arm64.
- **The archives do not change**, in name and content, also those of a pre-release: a build that uses a
  release takes a pre-release by its version alone. An archive for the installation as a custom
  integration can come later in the move, as a change of its own.
- **The version of a build stays as it is**: from `git describe`, with `-dirty` and `-non-git`. New is
  only that the build of a tag fails when the tag differs from the manifest of the driver.
- **Pre-releases** `0.30.0-alpha.N`, `-beta.N` and `-rc.N`, with the identifier and the name of the
  released driver. They never replace the release or the image `latest`.
- **The macOS archive of the test tools goes** from the requirements. Its build is disabled since
  #179.

Not in this change: the test tools as a crate of their own, the environment and the advertisement of
the driver (M10); the simulated Home Assistant (M2); everything that talks to Home Assistant (M3 on).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `packaging-release`: the build targets, the check of a tag, the archives, the image, pre-releases, the
  checks of licences and advisories (D-PK-1, D-PK-4 to D-PK-7, ADR 0004).
- `driver-runtime`: what the version answer gives as `api` (D-DR-3), and the option `-c`, which no longer
  has an effect (D-DR-1).

## Impact

**Integration API.** The new driver serves it through the SDK, which implements version 0.21.1. It
answers `get_driver_version`, `get_driver_metadata`, `get_device_state`, `get_available_entities` (an
empty list), `get_entity_states` and the subscriptions. `min_core_api` stays 0.20.0. No Home Assistant
messages are added or changed.

**Stored data and upgrades.** None. A pre-release takes the place of the released driver, with the same
identifier and the same configuration directory. The driver of this change does not read or write there,
so a Remote that goes back to the released driver finds its setup unchanged.

**New dependencies** of the driver crate:

| Crate | Licence | Why |
|---|---|---|
| `ucr-integration` (git, `ecdbc15`), feature `journald` | MIT OR Apache-2.0 | The SDK |
| `ucr-integration-testing` (git, the same revision), tests only | MIT OR Apache-2.0 | The simulated Remote |
| `tokio` | MIT | Runtime |
| `tracing` | MIT | Logging |
| `rustls` with `aws-lc-rs` | Apache-2.0 OR ISC OR MIT; ISC AND (Apache-2.0 OR ISC) and more | The one crypto provider, installed at the start |
| `serde_json`, tests only | MIT OR Apache-2.0 | Reading answers |

Tools in CI only: `cargo-deny` and `cargo-about` (both MIT OR Apache-2.0), agreed with D-PK-6.

**Systems.** Hosted arm64 Linux runners become part of the build. The Buildroot toolchain is no longer
used on `sdk-migration`.
