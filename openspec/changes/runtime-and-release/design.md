# Design

## Context

Measured at commit `8f14da1`.

- `crates/intg-hass/src/main.rs` starts the driver, `lib.rs` has `start(builder, store, settings, options)`, which `main.rs` and the tests use.
- The SDK reads `UC_INTEGRATION_INTERFACE`, `UC_INTEGRATION_HTTP_PORT`, `UC_API_MSG_TRACING`, `UC_DISABLE_MDNS_PUBLISH`, `UC_MDNS_LOCAL_HOSTNAME`, `UC_SETUP_TIMEOUT`, `UC_LOG_LEVEL` and `RUST_LOG` (its book, "The environment variables").
- The tools of today (`crates/legacy/src/bin/`) run the controller of the driver with a simulated Remote, and stop after 30 seconds.

Compared on 2026-12-24 by running both executables:

| | Released driver | Driver on the SDK |
|---|---|---|
| Path `/` | 404 | accepted |
| `UC_INTEGRATION_INTERFACE=localhost` | starts | ends with an error that names the variable |
| `UC_INTEGRATION_HTTP_PORT=abc` | ends with an error | the same |
| Empty `UC_INTEGRATION_HTTP_PORT` | ends with an error | counts as not set |
| Advertisement | **none**: its library refuses the name of the computer, which does not end with `.local.`, and the driver logs an error | found, `hass` on `hass.local` |
| Two drivers in one network | - | the second is `hass (2)` on `hass-2.local` |
| Log | standard error, the address on standard output | standard output, or the journal |
| `UC_INTEGRATION_WEBSOCKET_TOKEN` | asks for the token, but only with a `configuration.yaml` that has the heartbeat; ends with an error without it | no effect |

### Results

- `ha-test` with a real server (2026-12-24, read only): 556 entities, done after 0.1 seconds; a wrong token ends it at once, an unknown host after 30 seconds, both with the exit code 1. No token in the log.
- The driver with the variables of the README: address, port, configuration directory, log level, and the advertisement with another host name and switched off.

## Goals / Non-Goals

**Goals**: the specification says what the driver on the SDK does at its start and in the network; the tools work without `crates/legacy`; the documentation is right for the first release on the SDK.

**Non-Goals**: the removal of `crates/legacy`, the release workflow of `main`, `configuration.yaml` in the archive and the option `-c` (all M11); new functions of the tools.

## Decisions

### D1. The driver gets no code for its runtime

Everything that `driver-runtime` changes is done by the SDK. The driver does not test it again: the tests of the SDK cover it, and `tests/start.rs` stays as it is, with what the driver decides.

### D2. The tools run the driver itself

The crate `crates/ha-tools` has the two programs. Each reads the settings with `SettingsStore`, starts the driver in its process with `intg_hass::start`, on a free port of the local computer and without advertisement, and connects the test client of the SDK as the Remote:

- `ha-test`: `connect`, `get_entity_states`, `disconnect`.
- `voice-command`: `connect`, `voice_start` for the entity `assist`, the audio, the events up to `finished` or `error`.

So they do what the driver does, as today, with little code. The alternative is to use `ha-client` directly. It gives the reason of a failure as a value, but has to repeat the voice session and the list of the entities, and then tests something else than the driver.

A tool tells the driver nothing about its Remote (`manual_answers` of the test client), so the Unfolded Circle component of Home Assistant gets no name and does not take it for one, as today.

The programs are built as `sdk-ha-test` and `sdk-voice-command`, since `crates/legacy` has programs with the names of today, and get those names in the archives. This ends with the cutover.

The tools never write settings: the options change them in memory only. A run takes at most 30 seconds, as today.

### D3. Tracing and log of the tools

The log level is `debug` unless `RUST_LOG` says otherwise, and `--trace` sets the tracing of the Home Assistant messages, as today. The access token is in no message (`home-assistant-connection`).

### D4. Build of the tools

A job of the workflow builds the crate on `ubuntu-22.04`, for an older C library, and on Windows, and packs the archives with the names and the content of today. It runs for every pull request into `sdk-migration`, so that a change that does not build on Windows is seen. The job for pre-releases takes the archives from it. `cargo deny` and the list of third-party licences stay as they are: they cover the driver.

### D5. Documentation

The README loses the configuration file, the general `UC_` rule and Actix, and gets the table of the variables, the start of an external driver, and what is gone. The section on the entities stays. `docker/README.md` loses the notice of the branch and the configuration file.

### D6. The advertisement is a build feature

`intg-hass` has the feature `mdns`, off by default as today, which enables the one of the SDK. `tools/build-release.sh` sets it for every executable but the one for the Remote. The list of third-party licences and `cargo deny` include it.

## Risks / Trade-offs

- [A user of an external driver relies on the secure listener] → It is named in the changelog as a breaking change, with the reverse proxy as the replacement.
- [`RUST_LOG=uc_intg_hass=debug` in a start script has no effect any more] → The new origin `intg_hass` is in the README and the changelog.
- [The advertisement could disturb the network, as the README warns today] → The warning is from 2023 and an older version of the library. It is replaced by how to switch the advertisement off.
- [The SDK or its test client does not build on Windows] → The first task of the group finds out. A gap becomes an issue of the SDK.

## Migration Plan

Nothing to migrate. An external driver with a host name in `UC_INTEGRATION_INTERFACE` has to name the IP address.

## Open Questions

None.

Answered by the maintainers on 2026-12-24:

- **RR-1, the token of an external driver**: the SDK reads it from `UC_INTEGRATION_WEBSOCKET_TOKEN`. The name works in the released driver today, together with a `configuration.yaml`. The SDK does it since `8720b13` ([#246](https://github.com/unfoldedcircle/integration-rust-sdk/issues/246)); the driver has no code for it.
- **RR-2, the crate of the tools**: D2, with `clap` and `hound` as today.
- **RR-3, the end of the tools**: when they are done, with the exit code 1 if they failed. Today `ha-test` always runs for 30 seconds and ends with 0. The undocumented variables `HA_TEST_RUN_SECS`, `HA_TEST_DOUBLE_CONNECT` and `HA_TEST_LANGUAGE` go.
- **RR-4, the host name of the advertisement**: that of the SDK, `hass.local`. The README names `UC_MDNS_LOCAL_HOSTNAME` for more than one external driver in a network.
- **RR-5, the executable for the Remote**: without the advertisement, as today (D6).
