# Dispositions

Every known defect, quirk and open request that touches a baseline capability, with a decision.

| Decision | Meaning |
|---|---|
| **Keep** | The behaviour of driver 0.20.x stays. The baseline states it, or leaves it out where it is a quirk nobody relies on. |
| **Fix** | A defect. The baseline does not state it as a requirement, and does not state the fix either: the change that fixes it carries the requirement as a spec delta. The note says where the fix is expected. |
| **Defer** | Not part of the baseline or the move to the SDK. Stays an issue. |
| **Drop** | The behaviour is not written as a requirement and need not be carried over. |
| **Open** | Needs a decision by the maintainers before the batch is approved. |

## driver-configuration

| Id | Item | Driver 0.20.x today | Decision | Note |
|---|---|---|---|---|
| D-DC-1 | Stored 100 reconnect attempts of early versions | A setup stores every setting, so a file written by v0.2.0 to v0.5.0 holds `reconnect.attempts` 100, the default of that time (unlimited since v0.5.1). The stored value is used: such an installation gives up after 100 failed reconnect attempts, until a setup changes it. | **Fix** (maintainer, 2026-12-23): such an installation reconnects without a limit. It prevents support requests. Fixed on `main` while the baseline was written, and stated since as the requirement "100 reconnect attempts are read as no limit". | A stored 100 cannot be told from a value the user chose, so every 100 is read as no limit: a user cannot choose a limit of exactly 100 attempts. |
| D-DC-1a | Stored connection timeout of early versions | A file written before v0.7.0 holds `connection_timeout` 3, the default of that time (6 since). The stored value is used. | **Keep** | Without effect as documented: a connection attempt is limited by the request timeout, 6 seconds by default, and the connection timeout only counts when it is longer. |
| D-DC-2 | No version in the stored file | The file has no version member. An earlier format is recognised only by the settings it lacks. | **Keep** | New settings need a default. A change that cannot be expressed with a default would need a version member; none is planned. |
| D-DC-3 | A stored file that cannot be used is ignored silently | The driver logs an error and starts without the file. The user sees a driver that needs a setup; the next setup overwrites the file. | **Keep** (maintainer, 2026-12-23); the file is left as it is. | integration-androidtv keeps a damaged configuration apart under another name before a setup overwrites it. |
| D-DC-4 | The stored file is written in place | The file is truncated and written. A power loss in between can leave an empty or partial file, which is then ignored (D-DC-3): the installation loses its setup. | **Fix**: the file is replaced as a whole, so it holds the settings before the setup or the ones after it. Not in the baseline. | Expected in the change of the move to the SDK that stores the settings with the SDK's configuration store, which replaces a file as a whole; a patch on `main` before it is possible. |
| D-DC-5 | A setup stores values of other sources | A setup stores all settings in effect. A value that came from the environment, or from the read-only configuration file (D-DR-1), is written into the stored file with it. | **Keep** | A value of the environment has no effect in the stored file while the variable is set, because the environment comes after the stored file. |
| D-DC-6 | The environment overrides what a setup stored | With `UC_HASS_URL` or `UC_HASS_TOKEN` set, a setup that enters another address or token is used until the driver restarts; then the environment counts again. | **Keep** | This is how the container image is configured without a setup. |
| D-DC-7 | An address file without a token file | When only the address file exists, the setup page shows that address in its address field, and completing the setup stores it. | **Keep**; not specified. | The case does not occur: in the Core-API the address is an optional addition to a token (`POST /auth/external/{system}`), so the address file never exists without the token file. The Home Assistant component always sends both (hass-unfoldedcircle, `helpers.py`, `register_system_and_driver`). A token without an address is possible and is specified. |
| D-DC-8 | An address of the Remote with another scheme | An address in the file `ws-ha-api-URL` that is a URL with another scheme than `ws`, `wss`, `http` or `https` is used as it is; the connection fails. | **Keep**; not specified. | A stored address with such a scheme makes the stored file unusable (specified). |
| D-DC-9 | Other settings in the stored file | The stored file is read as a layer of the whole configuration, so a member next to `hass`, such as the settings of the WebSocket server, would be applied too. The driver never writes one. | **Drop**: only `hass` is read. | Inferred from how the file is read; not documented and not used by the driver. |

## driver-runtime

Recorded ahead of batch 7, which specifies this capability.

| Id | Item | Driver 0.20.x today | Decision | Note |
|---|---|---|---|---|
| D-DR-1 | The read-only configuration file | The driver reads an optional read-only file with default settings when it is started, `configuration.yaml`, in YAML. Its values come after the defaults and before the stored file. | **Drop** (maintainer, 2026-12-23): the driver on the SDK does not need the file, unless setting default values still makes sense. If a file with defaults stays, it may be a JSON file, above all if that needs fewer dependencies. | The baseline does not state the file as a requirement, also not as a source of the Home Assistant settings in `driver-configuration`. The settings themselves are specified in batch 7. The change of the move to the SDK that covers the settings decides whether a file with defaults exists. |
