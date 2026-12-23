# Proposal

## Why

The driver on the SDK has no settings yet. It has to read what the released driver has stored, or an update
costs a user their setup. The released driver reads its settings with the library `config`, which merges YAML,
JSON and every environment variable that fits, and writes the stored file in place: a power loss while it
writes leaves a damaged file, and the installation needs a new setup (disposition D-DC-4). This change (M4 of the
[migration plan](../../../docs/sdk-migration/PLAN.md)) gives the new driver its settings, without that library.

## What Changes

- **The stored file `home-assistant.json` is read as it is**, of every version since 0.2.0, the first one with a
  setup. A setting that is missing has the default of today, and a value is accepted in every form the released
  driver accepts.
- **It is written as a whole**, with the configuration store of the SDK: after a power loss it holds the settings
  before the setup or the ones after it (D-DC-4).
- **The released driver can read what this driver writes.** Every member of the format of today is written, also
  `reconnect.attempts` and `disconnect_in_standby`, which the driver on the SDK will not use (D-CL-8, ADR 0003). So a
  user can go back to the released driver after a pre-release.
- **Only the member `hass` of the file is read** (D-DC-9).
- **No read-only file with defaults** (D-DR-1, decided and prepared with M1) **and no general rule for `UC_`
  variables** (D-DR-7): `UC_HASS_URL` and `UC_HASS_TOKEN` stay, `UC_HASS_RECONNECT_ATTEMPTS` goes.
- **The connection data the Remote provides** in the directory `UC_TOKENS_HOME` comes before every other source, as
  today, is read for each connection, and is never stored.
- **The driver reads its settings when it starts**, and does not start if `UC_HASS_URL` is no usable address, as today.

Not in this change: the connection that uses the settings (M5), the setup that changes them (M8), the variables of
the listener, the advertisement and the tracing (M10). `disconnect_in_standby` and the reconnect attempts lose their
effect with M5; here they are only read and stored again.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `driver-configuration`: the stored file is replaced as a whole, only `hass` is read, it stays readable for the
  released driver.
- `driver-runtime`: the environment variables that change a setting are named; the general rule goes.

## Impact

**Integration API and Home Assistant WebSocket API.** Not touched.

**Stored data and upgrades.** This is the change that reads them. No setting is lost and no value changes its
meaning. The stored file is not touched when the driver starts, only by a setup. Differences:

- The new file can be read by the user the driver runs as and by nobody else (mode 0600); today it gets the mode of
  the system, usually readable for all. It holds the access token.
- A container that mounts the single file `home-assistant.json` instead of the directory cannot store a setup: a
  mounted file cannot be replaced. The setup then fails with an error and the settings stay as they were. The
  documentation of the image describes the directory, which works.
- With `UC_USER_CFG_FILENAME` the format of the file is JSON, whatever the name ends with. The released driver takes the
  format from the ending, and cannot read its own file again when it does not know the ending.

**Identity in `driver.json`.** Unchanged.

**Dependencies.** The crate `intg-hass` gets `serde`, `serde_json` (both MIT OR Apache-2.0, in the workspace already)
and `url` 2 (MIT OR Apache-2.0). `url` is a dependency of the released driver and is in the tree of the SDK already;
`Cargo.lock` gets no new package. The library `config` (MIT OR Apache-2.0) and what it brings for YAML, TOML and others
is not used by the new driver.
