# Design

## Context

### Current State Analysis

Measured against `8daf588`.

- **Sources** (`crates/legacy/src/configuration.rs:346-388`): the library `config` lays the defaults, the read-only YAML
  file, the stored file and every variable that starts with `UC_` over each other and converts the result into the
  settings. If that fails, it is done again without the stored file; if that fails as well, the driver ends
  (`main.rs:64`).
- **The conversion is generous**: a number may be a text, a switch may be `yes`, a fraction is rounded, a group with
  one member keeps the defaults of the rest, and a stored address that is not valid does no harm when the
  environment has another one.
- **Checks** (`configuration.rs:390-426`): reconnect and heartbeat settings out of range are replaced as a group, 100
  attempts are read as 0, `http` and `https` become `ws` and `wss`, another scheme is an error.
- **The stored file** is written in place with `fs::write` (`:462-470`), with every setting in effect.
- **The format has changed four times** since 0.2.0, the first version with a setup, each time by one more member:
  `heartbeat.ping_frames` (0.6.0), `request_timeout` (0.7.0), `disconnect_in_standby` (0.8.0) and
  `disable_cert_validation` (0.13.0). Read from the tags.
- **Connection data of the Remote** (`:184-249`): the files `ws-ha-api` and `ws-ha-api-URL` in `UC_TOKENS_HOME` are read
  whenever the address or the token is needed.
- **The new driver** (`crates/intg-hass`) has no settings. It accepts `-c` and does not read the file (M1).

### What the SDK provides

`ucr_integration::config::ConfigStore` keeps a value as a JSON file: it writes a temporary file next to it, syncs it and
renames it, with the mode 0600; `config_dir()` is `UC_CONFIG_HOME` or the working directory. Its `load` takes strict
JSON of the type only, so this change reads the file itself (D2). Nothing is missing in the SDK.

## Goals / Non-Goals

**Goals**: every installation keeps its settings; the released driver can read the file after this driver has
written it; no library for configuration.

**Non-Goals**: the use of the settings (M5), the limits of the setup (M8), the variables of the listener, the
advertisement and the tracing (M10), `UC_DISABLE_CERT_VERIFICATION` and `UC_HASS_MSG_TRACING` (with the connection, M5).

## Decisions

### D1. One type for the file and for the settings in effect

`ConnectionSettings` with its groups `Reconnect` and `Heartbeat` is what the file holds and what the driver uses,
with the names and units of the file. Only the address and the token have a second form: in the file they are
texts, in effect the address is a checked URL. Every member has its default, so a file may lack any of them.

- Alternative: a type for the file and one for the driver. Rejected: thirteen settings twice, and nothing gained.

### D2. Read as generously as today, written strictly

Numbers and switches are read in each form the released driver takes. A byte order mark is skipped, and of a member
that is there twice the last one counts. What is written has numbers and booleans.

- Why: files are written by hand, for a container above all, and an update must not cost a setup.
- The error for the log names the position of a syntax error, or that a value has the wrong type, and never content:
  it could be the access token.

### D3. The order of the sources

Default, file, environment, as today; the address is checked after that, so a stored address that is not valid does no
harm when `UC_HASS_URL` is set. If the stored address is the one that counts and is not valid, the whole file is
ignored, as today. An invalid `UC_HASS_URL` ends the start with an error that names the variable.

### D4. Written as today, as a whole

`ConfigStore` writes all settings in effect (D-DC-5), every member of the format of 0.20, also the two without
effect. So a pre-release can be replaced by the released driver at any time. That was to be decided with this change
(question Q1 of the plan); it costs nothing, and it is the safer answer.

### D5. What the Remote provides stays apart

`SettingsStore::access(&settings)` gives the address and the token for a connection: from the two files, each on its own,
or else from the settings. It is asked for each connection and is a type of its own, so it cannot get into the stored
file by mistake.

### D6. The environment is given, not read

The variables are read at one place, by a function that the caller passes. So the tests need no variables of the
process, which are shared by all tests.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| `connection_timeout`, `request_timeout` | 0 to 255 seconds, as today | The file counts as damaged |
| `max_frame_size_kb` | 64 bits, as today: the setup of the released driver takes any number | The file counts as damaged |
| Reconnect and heartbeat | The limits of the living spec | The defaults of the group |
| Reads | The stored file once at the start, the two files of the Remote once for each connection; both are small and local | — |

## Risks / Trade-offs

Failure Mode Analysis of the stored file:

- [Power loss while it is written] → The old or the new file is there (`ConfigStore`). A leftover `.tmp` is removed by the
  next write.
- [Damaged, or a value of the wrong type] → Logged, the file stays, the driver needs a setup, as today.
- [Not readable: rights, a directory in its place] → The same.
- [Not writable, or a file system without space] → The setup gets the error, the old file and the settings in effect stay.
- [The single file is mounted into a container] → It can be read, and it cannot be replaced: a setup fails with an error.
  Today it is written in place and works. Question SS-2.
- [The released driver reads the file afterwards] → Every member is there in its form. Compared below.
- [Two writers] → One: the setup (M8).
- [A token in the log] → No error and no `Debug` output shows the address or the token.
- [The Remote changes its files while they are read] → A token without its address can be read. The attempt fails, and
  the next one reads both again.

## Comparison with the released driver

A throwaway program gave both drivers the same 714 files under 9 environments: the fixtures, damaged files, and every
setting missing and with 38 other values. 6426 cases:

- Every file the new driver wrote was read back by the released driver with the same settings.
- It showed two mistakes of the first version, both corrected: a very large `max_frame_size_kb`, which the setup accepts,
  and a byte order mark each cost the setup.
- What stays different is not worth code: a negative fraction and a number like `1e30` for a time are no number, a token
  that is a number and not a text is no token, `NaN` and `inf` as the factor give the defaults, and a list in place of a
  group is accepted.

## Migration Plan

Nothing uses the settings before M5: the driver reads them at its start and logs whether a setup is needed. Verified by
unit tests with a file of each format, by the comparison above, and by a test that starts the program with an address
it cannot use. The upgrade of an installation on a Remote is a device check of M11.

## Open Questions

None blocks the implementation: each has the behaviour of today, or a decision of the baseline.

| # | Question | In this change | Alternative |
|---|---|---|---|
| SS-1 | An empty `UC_HASS_URL` ends the driver, and an empty `UC_HASS_TOKEN` hides the stored token: a container setup that passes variables on without a value gets this. The SDK counts empty variables as not set | As today | Empty counts as not set, for both |
| SS-2 | A container that mounts the single file `home-assistant.json` cannot store a setup any more, since a file is replaced as a whole (D-DC-4). The documentation of the image names the directory only | The setup fails with an error; noted in the changelog with the setup (M8) | Ask the SDK to write in place when the file cannot be replaced |
