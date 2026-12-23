# Design

## Context

Current State Analysis against `sdk-migration` at `66948ea`.

- **One package** `uc-intg-hass` 0.20.0 at the root (`Cargo.toml`): the driver (`src/main.rs`) and the
  tools `ha-test` and `voice-command` (`src/bin/`). Features `mdns-sd`, `zeroconf`, `audio`. No
  lints; the release profile is `strip = true`. The toolchain is 1.98.1 (`rust-toolchain.toml`).
- **Tests**: 727 unit tests and 19 connection tests (`tests/ha_connection.rs`).
- **Metadata**: `resources/driver.json`, embedded by `src/configuration.rs:83`. `version` is empty and
  filled in from `git describe` by `build.rs`. It has no `port`.
- **Command line**: `src/main.rs:42` takes `-c <file>`, `--version` and `--help`, and refuses others.
- **Build** (`.github/workflows/build.yml`): Linux x86-64 on `ubuntu-22.04`; the Remote with the
  Buildroot toolchain, the linker and `target-cpu` in `.cargo/config.toml`; the tools for Linux and
  Windows; a release for every tag `v[0-9]+.[0-9]+.[0-9]+*`, and with it the image `latest`.
- **Checks**: `cargo audit` on `main` only (`audit-on-push.yml`), failing since 2026-09-15 or earlier; `cargo about`
  by hand.

What this change replaces: the build, the packaging and the image. No code of the driver of today is
changed.

Tried in a throwaway copy on 2026-12-23, x86-64:

| Tried | Result |
|---|---|
| The driver of today in `crates/legacy` next to a skeleton on the SDK at `3c1f9ac`, one `Cargo.lock` | All 746 tests pass. No version in the lock file changed, 48 packages were added |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passes, also for `crates/legacy` |
| `cargo deny` for the new driver | Licences, sources, bans and advisories pass. For the driver of today: `h2` 0.3.27 (RUSTSEC-2026-0258), `chrono` unmaintained |
| Release build in `rust:1.98.1-bookworm` | 56 s, 8.8 MB, needs glibc 2.34, no package to install |
| Start in `gcr.io/distroless/cc-debian12` | Starts, advertises, ends on SIGTERM with exit code 0. It listens on **9090**, the default of the SDK |
| Merging a later commit of `main` | Changes in `src/` follow to `crates/legacy/src/`. A change of `Cargo.toml` conflicts |

## Goals / Non-Goals

**Goals:**
- An executable in the archive of today, which takes the place of the released driver, built by CI for
  every change.
- Every rule of the project checked by CI from the first line of the new driver.
- No way to publish something of the move as the released driver.

**Non-Goals:**
- Any change of `crates/legacy`, or a release from it on this branch.
- The advertisement, the environment, the authentication and the path of the endpoint: the SDK's from
  the first start, their requirements change with M10. Until then the living specs describe the driver
  of today there.
- A setup flow. The driver ends a setup at once with success (tried).

## Decisions

### D1 Two crates now, the others with their changes

`crates/legacy` keeps the package name `uc-intg-hass`, its lock entries, features, `build.rs` and
`resources/`; `git mv` keeps the history. It does not take the lints of the workspace. `crates/intg-hass`
is a library and an executable, so that tests start the driver in process. `ha-client`, `fake-ha` and
`ha-tools` come with M2, M3 and M10.

Workspace lints as in integration-androidtv: `unsafe_code = "forbid"`, `missing_docs = "warn"`, clippy
`all = "deny"`, `unwrap_used = "warn"`. Profile of ADR 0004: `lto = true`, `codegen-units = 1`,
`strip = true`; it applies to `crates/legacy` as well, which is not released.

*Alternative:* the driver of today stays at the root. Rejected: the root cannot be both a package with
its rules and a workspace with others, and every path would change again at the cutover.

### D2 The metadata

`driver.json` moves to the root, as a copy of the one of today with the identifier `hass`, an empty
version and **`port` 8000**. Without the port the SDK listens on 9090. It is embedded in the executable;
an archive holds none, as today. `release_date` is set by hand with a release, as today.

### D3 The version

The logic of today is taken over unchanged into `crates/intg-hass`: the git part of `build.rs`
(`git describe --match "v[0-9]*" --tags HEAD`, or the short commit identifier) and `APP_VERSION` of
`src/startup.rs` with `-dirty` and `-non-git`. The driver gives the result to the SDK, which takes up to
40 characters for this purpose and logs a warning above 20.

- Until the first tag `v0.30.0-alpha.1`, a build of the branch has a version such as
  `0.20.0-130-g969f316`, as today.
- The names of the archives and `version.txt` come from `git describe` in the workflow, as today.
- The build runs in a container, where git refuses a repository of another user: the version would be
  `<manifest>-non-git` without an error. The build runs as the user of the directory, and compares
  the version of the executable with `git describe`.

New: the build of a tag fails when the tag differs from the manifest (D-PK-7). The manifest starts at
`0.30.0-alpha.1`. `tools/git-tag.py` reads `crates/intg-hass/Cargo.toml` and accepts pre-releases as well.

### D4 What the driver does

`main`:
1. takes `--version`, `-V`, `--help`, `-h`, and `-c`/`--config` with a file, which it ignores with a
   warning (WS-3); any other argument ends it with an error, as today. Read by hand: three options need no
   crate;
2. starts the logging of the SDK, creates its `ShutdownSignal`, installs `aws-lc-rs`;
3. binds with the embedded metadata and logs identifier, version and address;
4. runs until the stop signal.

### D5 The build

One workflow, `build.yml`, replaced on the branch. Pushes and pull requests of `sdk-migration`, tags
`v0.30.*`.

| Job | Runner | What |
|---|---|---|
| `check` | ubuntu-24.04 | format, clippy and tests of the workspace, documentation, headers |
| `dependencies` | ubuntu-24.04 | `cargo deny check licenses sources bans`, the licence list is up to date |
| `advisories` | ubuntu-24.04 | `cargo deny check advisories`; on a pull request it does not block |
| `driver` ×3 | ubuntu-24.04-arm, ubuntu-24.04 | the executable for the Remote (`cortex-a55`), for the arm64 image (without) and for Linux x86-64 |
| `image` | ubuntu-24.04 | the image for both platforms from the two executables |
| `pre-release` | ubuntu-24.04 | tags only, after all jobs above |

- The executables are built with `docker run rust:1.98.1-bookworm`, pinned by digest. A step checks that
  the image has the version of `rust-toolchain.toml`.
- `target-cpu=cortex-a55` is given by the job of the Remote as `RUSTFLAGS`, not by `.cargo/config.toml`:
  the two arm64 builds have the same target. The leftovers there go (the linker of the Buildroot
  toolchain, the 32-bit Arm target, D-PK-17); the setting for Windows stays for the tools.
- `tools/build-release.sh` builds the executable, checks with `objdump` that no newer glibc than 2.34 is
  needed, and compares its version with `git describe`. `tools/smoke-test.sh` starts it in the image, also
  the one for the Remote: the log has the identifier and the version, it accepts a connection, `/config`
  belongs to user 10000, there is no shell, and SIGTERM ends it with exit code 0. Both scripts run on a
  computer as in CI.
- `tools/package.sh` packs the archive with the name and the files of today, `configuration.yaml`
  included although the driver does not read it, and reads it back.
- `docker/Dockerfile` after the draft of spike S2, on `gcr.io/distroless/cc-debian12` by digest. Nothing
  runs in the target platform, so no emulation is needed. `docker/build.sh` builds it locally.
- The test tools are not built for a pre-release (WS-2): they come from `crates/legacy` until M10, and the
  released ones do the same.

*Alternative:* the workflow of `main` with more conditions. Rejected: its tag path publishes `latest`.

### D6 Publishing

`pre-release` runs only when the version has a pre-release part, the tag is on `sdk-migration`, and the
files are the two archives and their hash file. It creates the GitHub release with `--verify-tag --prerelease
--latest=false`, and pushes the image with the version as the only tag. A tag `v0.30.0` fails until M11
adds the path of a release.

### D7 Dependency checks

- `deny.toml` as in integration-androidtv: the licences of the built graph, the registry and the two
  repositories `integration-rust-sdk` and `api-model-rs`, the bans of `ring`, `openssl`, `openssl-sys`
  and `native-tls`, for the three targets of D5.
- `crates/legacy` is excluded: it goes at the cutover, and its advisories are a matter of `main`.
- `about.toml` with the same licences for `crates/intg-hass`; `THIRD-PARTY-LICENSES.md` is committed and
  compared. The two templates of today are replaced by one.
- `audit-on-push.yml` runs for `main` only and stays until M11.

### D8 Fixes on `main`

`main` is merged as before. Git follows the move for `src/`, `tests/` and `resources/`. A change of the
root `Cargo.toml` conflicts and is made in `crates/legacy/Cargo.toml`; `Cargo.lock` is written again by
cargo. `CONTRIBUTING.md` says so.

## Bounds

| What | Bound | When exceeded |
|---|---|---|
| Version | 40 characters (the SDK) | The driver does not start; the longest form of today, `0.30.0-alpha.12-130-g969f316-dirty`, has 34 |
| glibc needed | 2.34 | The build fails |
| Jobs | 30 minutes | The job is ended |
| Archives of a change | 3 days, as today | Deleted by GitHub |

The limits of the server (message size, connections, heartbeat) are the SDK's defaults.

## What the SDK does not provide

Nothing that this change needs. Its packaging script builds a static musl executable, which ADR 0004
decided against, so the driver has its own.

## Risks / Trade-offs

- [A pre-release tag is pushed on a commit without this workflow] → GitHub runs the workflow of the
  tagged commit, which would publish the driver of today as a release and as the image `latest`. No tag
  `v0.30.*` until the implementation is merged, and after it only on `sdk-migration`, with
  `tools/git-tag.py`. On `main` such a tag starts nothing since #182.
- [A pre-release overwrites `latest`] → The job has no code that names `latest`; it fails for a version
  without a pre-release part; the first tag is checked by the maintainers.
- [The executable for the Remote does not start on it] → The need for glibc 2.34 is checked in CI; the
  device check starts the driver of the pull request.
- [The arm64 executable uses instructions a Raspberry Pi 4 lacks] → It is built without `target-cpu`. A
  hosted runner has more than a Raspberry Pi 4 and does not show this: a device check.
- [Shutdown: the system ends the driver while it starts] → The signal is taken before the bind, and CI
  checks the end by SIGTERM.
- [A fix on `main` is lost in the move] → D8; `crates/legacy` runs all its tests on every change.
- [The hosted arm64 runners fail] → No archive for the Remote until they are back. The arm64 build can
  be cross-built in the same image (tried in spike S2).
- [A pre-release is used in place of the released driver and has no function yet] → The notes of the
  pre-release say what works.
- [A pre-release changes the stored setup of a Remote, and the released driver cannot read it] → Not
  possible here: nothing is stored (device check 5.1). To be decided with the first change that writes
  settings.

## Migration Plan

Nothing is migrated: no stored data, no change of `main`.

Verification target:
- unit tests and tests with the SDK's `TestRemote`: version, metadata, empty list of entities;
- CI: all jobs green, archives and image from the pull request;
- **device checks by the maintainers**: the archive on a Remote Two and a Remote 3; the image on an x86-64
  computer, on a computer with an Apple processor and on a Raspberry Pi 4 or similar.

Rollback: use the released version again, or revert the pull request.

## Open Questions

None. Decided by the maintainers on 2026-12-23: the names of the archives stay (WS-1), no test tools in
pre-releases until M10 (WS-2), `-c` is accepted and ignored (WS-3), one archive for the Remote,
compatible with the one of today (WS-4), the logic of the version is not changed (WS-5).
