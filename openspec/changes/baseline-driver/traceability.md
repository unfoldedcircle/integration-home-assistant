# Traceability

Where each baseline requirement comes from. Source locations refer to the driver at commit
`f880057` (`main`, 0.20.0 plus the `play_media` fix, `uc_api` 0.27.1 and the conversion of the
media position time). `#n` is an issue and `PR n`
a pull request of this repository; `vX.Y.Z` is the release whose changelog names the behaviour.
"Core-API" is the REST API of the Remote (`unfoldedcircle/core-api`, `UCR-core-openapi.yaml`);
"hass-unfoldedcircle" is the Unfolded Circle component for Home Assistant
(`JackJPowell/hass-unfoldedcircle`, `custom_components/unfoldedcircle`), both read on 2026-12-23.

A requirement with a disposition rests on a quirk, or has a known defect next to it; see
[dispositions.md](dispositions.md).

## driver-configuration

| Requirement | Evidence | Disposition |
|---|---|---|
| An update keeps the configuration | `src/configuration.rs:339-354`; `src/controller/mod.rs:133-141`; the migration comments at `src/configuration.rs:140`, `:148`, `:152` | — |
| The settings of a setup are stored in one file | `src/configuration.rs:33-39`, `:448-467`; `README.md` "Configuration" and "Environment Variables"; `docker/Dockerfile` (the volume); v0.2.0 | — |
| The stored file holds one object with the Home Assistant settings | `src/configuration.rs:441-456`, `:366-369`; `resources/home-assistant.json` | D-DC-9 |
| Stored address and access token | `src/configuration.rs:129-132`, `:211-218`; `src/controller/handler/setup.rs:115-133` | — |
| Stored connection settings | `src/configuration.rs:133-155` | — |
| Stored reconnect settings | `src/configuration.rs:269-280` | — |
| Stored heartbeat settings | `src/configuration.rs:293-308` | — |
| A file of an earlier version is read | `src/configuration.rs:140-154`, `:259-267`, `:298-299`, `:361-369`; the first stored format in commit `32e8cf5` (v0.2.0); the test `user_configuration_of_an_early_version_is_read`, added with the fix of D-DC-1; v0.6.0 (`ping_frames`), v0.7.0 and #47 (`request_timeout`), v0.8.0 and #50 (`disconnect_in_standby`), v0.13.0 and PR 71 (`disable_cert_validation`) | D-DC-2 |
| 100 reconnect attempts are read as no limit | `src/configuration.rs` (`LEGACY_RECONNECT_ATTEMPTS`, `check_cfg_values`) and its tests `reconnect_attempts_of_an_old_default_are_unlimited` and `user_configuration_of_an_early_version_is_read`, in the commit that fixed D-DC-1; v0.5.1 and #35 (the default became unlimited) | D-DC-1 |
| A stored value is used as it is stored | `src/configuration.rs:366-369`; defaults changed in v0.5.1 and #35 (`reconnect.attempts` 100 to 0) and in v0.7.0 and #47 (`connection_timeout` 3 to 6) | D-DC-1, D-DC-1a |
| Reconnect and heartbeat settings out of range are replaced by the defaults | `src/configuration.rs:383-398`, `:282-291`, `:310-318` | — |
| An address with an HTTP scheme is a WebSocket address | `src/configuration.rs:191-200`, `:245-257`, `:400`; its tests at `:474-520`; `src/controller/handler/setup.rs:673-686` | D-DC-8 |
| A stored file that cannot be used does not stop the driver | `src/configuration.rs:339-354`, `:401-409`; its test at `:522-528` | D-DC-3 |
| The driver needs a setup without an address or a token | `src/controller/mod.rs:133-141`; `src/controller/handler/ha_connection.rs:111-121`; v0.11.0 ("Avoid initial failed Home Assistant login attempt"); `docker/README.md` "Run" | — |
| A setup stores all settings before it ends | `src/controller/handler/setup.rs:113`, `:183-192`; `src/configuration.rs:448-456` | D-DC-4, D-DC-5 |
| A setup whose settings cannot be stored fails | `src/configuration.rs:448-456`; `src/controller/handler/setup.rs:183-186` | — |
| Settings come from several sources in a fixed order | `src/configuration.rs:330-381`; `README.md` "Configuration"; `docker/README.md` "Run" | D-DC-6 |
| Connection data provided by the Remote comes first | `src/configuration.rs:42-45`, `:173-243`; PR 60; v0.11.0; Core-API `POST /auth/external/{system}` (credential files in `UC_TOKENS_HOME`, `{token_id}` and `{token_id}-URL`); hass-unfoldedcircle `const.py` (`UC_HA_TOKEN_ID = "ws-ha-api"`) | D-DC-8 |
| Connection data of the Remote is read for each connection and never stored | `src/configuration.rs:227-242`; `src/controller/handler/ha_connection.rs:111-112`; `src/controller/handler/setup.rs:113-133`, `:213-323` | D-DC-7 |
| The driver declares that it takes connection data from the Remote | `resources/driver.json:3-8`; PR 60; Core-API `GET /auth/external` (the feature `auth.external_tokens`) | — |
| The driver identifier is hass | `resources/driver.json:2`; `src/configuration.rs:415-439`; Core-API `POST /auth/external/{system}` (the system identifier is the driver identifier); hass-unfoldedcircle `const.py` (`UC_HA_SYSTEM = "hass"`, `UC_HA_DRIVER_ID = "hass"`) | — |
