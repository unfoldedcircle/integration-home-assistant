[![Rust](https://github.com/unfoldedcircle/integration-home-assistant/actions/workflows/build.yml/badge.svg)](https://github.com/unfoldedcircle/integration-home-assistant/actions/workflows/build.yml)

# Home-Assistant Integration for Remote Two/3

This integration connects [Home Assistant](https://www.home-assistant.io/) (HA) with the
[Remote Two/3](https://www.unfoldedcircle.com/) and allows to interact with most Home Assistant entities on the remote.
Only a single HA server is supported.

The integration is included in the Remote firmware and no external service must be run to connect Home Assistant
with Remote Two/3. It can be run as an external integration for development or connecting multiple servers.

The integration requires WebSocket API access to communicate with Home Assistant.
See [Home Assistant documentation](https://www.home-assistant.io/docs/authentication/) for more information on how to
create a long-lived access token.

When using the 3rd party [Unfolded Circle for Home Assistant component](https://github.com/JackJPowell/hass-unfoldedcircle),
the connection parameters are automatically configured, and you don't need to manually set an access token.

The integration implements the Remote Two [Integration-API](https://github.com/unfoldedcircle/core-api) which
communicates with JSON messages over WebSocket. It is written in Rust with the Unfolded Circle
[Rust integration SDK](https://github.com/unfoldedcircle/integration-rust-sdk).

## Supported Home Assistant entities

The following HA entities are supported in the Unfolded Circle Remote:

- [Button](https://developers.home-assistant.io/docs/core/entity/button/)
- [Climate](https://developers.home-assistant.io/docs/core/entity/climate)
  - Supported: on/off, heat, cool, current temperature, target temperature.
  - Fan modes are planned, but not yet supported.
- [Cover](https://developers.home-assistant.io/docs/core/entity/cover)
  - Supported: open, close, stop, set position.
  - Tilt features are planned, but not yet supported.
- [Light](https://developers.home-assistant.io/docs/core/entity/light)
  - Supported: on/off, dimming, set color, set color temperature.
  - The color temperature is read and set in Kelvin, within the range of each light. Requires Home Assistant 2022.11
    or newer.
  - Color effects are not supported.
- [Media player](https://developers.home-assistant.io/docs/core/entity/media-player)
  - Media browsing and searching (if supported by the entity) were added in version 0.16.0.
  - Speaker groups need a Remote firmware that supports them. The group volume and moving the playback to another player
    are available for the players of Music Assistant.
- [Number](https://developers.home-assistant.io/docs/core/entity/number)
  - Requires Remote firmware 2.13.0 or newer, or core / Simulator version 0.82.0 or newer.
  - See [number entity mapping](#number-entity-mapping) for details.
- [Remote](https://developers.home-assistant.io/docs/core/entity/remote)
  - Supported: on, off, toggle, command, sequence.
  - Activities and command learning / deleting are not supported.
- [Select](https://developers.home-assistant.io/docs/core/entity/select)
  - Requires Remote firmware 2.8.4 or newer, or core / Simulator version 0.68.0 or newer.
- [Sensor](https://developers.home-assistant.io/docs/core/entity/sensor)
  - Numeric sensor values are sent as numbers. A sensor is numeric with the same rules as in Home Assistant: it has a
    unit of measurement, a state class, a display precision or a numeric device class (all except `date`, `enum`,
    `timestamp` and `uptime`, custom device classes are ignored). Floating point artifacts are removed by rounding to
    15 significant digits.
  - Other sensor values are sent as text, even if the text looks like a number, e.g. a version `1.10`.
  - The display precision of the sensor in Home Assistant is used as `decimals` option (max 6). It is retrieved after
    connecting and when the Remote reloads the available entities. A changed precision is applied with the next reload,
    or after the next connection to Home Assistant, for example after a standby. It can then show a moment after the
    states. Requires Home Assistant 2023.3 or newer.
  - Date, time and time span sensors are mapped to the same sensor entity device class. The value is sent as provided
    by Home Assistant and is formatted by the Remote.
    - `timestamp` and `uptime`: mapped to `timestamp`. Date and time in ISO 8601 format with UTC offset, e.g.
      `2026-11-15T04:23:31+00:00`.
    - `date`: date in ISO 8601 format, e.g. `2026-11-15`.
    - `duration`: number in the unit of measurement of the sensor, if it is `ms`, `s`, `min`, `h` or `d`. Sensors with
      another unit are mapped to a custom sensor.
      - The Remote formats a duration in `min`, `h` or `d` with the same logic as Home Assistant: as a time span,
        e.g. `1h 30m`.
      - A duration in `s` is shown as a time span from 120 seconds on, e.g. `7d 19h` for `673492` seconds. Home
        Assistant shows the number of seconds.
      - A duration in `ms` is shown as a number with the unit.
    - Remote firmware versions without support for these device classes show the unformatted value.
  - `monetary` sensors are mapped to a custom sensor with the currency code as unit, e.g. `CHF`. Without a display
    precision in Home Assistant, the `decimals` option is set to 2, as Home Assistant shows an amount of money.
  - Text values are translated like in Home Assistant, e.g. the state `returning_home` of an `enum` sensor is sent as
    `Returning home`.
    - The translations are retrieved from Home Assistant, in the language of the Remote. Home Assistant returns the
      english text if an integration is not translated to this language.
    - A value without a translation in Home Assistant is sent as is.
    - The language is retrieved from the Remote when it connects to the integration. After changing the language of
      the Remote, the sensor values are translated to the new language after the Remote has reconnected: with the next
      value update, or when the Remote next requests the entities or their states.
    - Requires Home Assistant 2023.3 or newer.
  - The value is `null` while the sensor is unavailable or unknown.
- [Binary sensor](https://www.home-assistant.io/integrations/binary_sensor/): mapped to sensor
  - Sensor entity device class: `binary`.
  - The Home Assistant device class is stored in the `unit` attribute.
  - The `value` attribute contains the `on` and `off` sensor text values from Home Assistant, `null` while unavailable
    or unknown.
- [Switch](https://developers.home-assistant.io/docs/core/entity/switch)
- [Input boolean](https://www.home-assistant.io/integrations/input_boolean/): mapped to switch
- [Input select](https://www.home-assistant.io/integrations/input_select/): mapped to select
- [Input number](https://www.home-assistant.io/integrations/input_number/): mapped to number
- [Counter](https://www.home-assistant.io/integrations/counter/): mapped to number

The following HA integrations are mapped to a button. The functionality is limited to trigger the default action and no
further interactions are possible:

- [Input button](https://www.home-assistant.io/integrations/input_button/)
- [Scripts](https://www.home-assistant.io/integrations/script/)
- [Scenes](https://www.home-assistant.io/integrations/scene/)

### Number entity mapping

HA number, input number and counter entities are mapped to the Remote number entity:

- The HA entity state is the `value` attribute. The `unavailable` and `unknown` HA states are mapped to the
  `UNAVAILABLE` and `UNKNOWN` entity states with a `null` value, otherwise the entity state is `ON`. A HA state which is
  not a number is mapped to `UNKNOWN` with a `null` value as well. Floating point artifacts are removed by rounding to
  15 significant digits, as for sensor values.
- The value range options `min`, `max` and `step` are taken from the HA entity attributes, `unit` from the
  `unit_of_measurement` attribute.
  - The smallest supported step size is 0.000001. A smaller HA step size is set to 0.000001.
  - `decimals` is derived from the number of decimal places of the step size, the minimum and the maximum value, up to
    6 decimal places. HA doesn't provide a display precision for these entities.
  - A counter without a minimum or maximum value is unbounded: `min` or `max` is set to `null`. The Remote shows it as
    a value field with increment and decrement buttons, and it can't be used with a slider.
- The HA display mode is mapped to the `display_mode` option: `auto` → `auto`, `slider` → `slider`, `box` →
  `stepper`. Counters don't have a display mode.
- The HA device class is mapped to the Remote device class, if a matching device class exists: `battery`, `current`,
  `duration`, `energy`, `humidity`, `illuminance`, `power`, `temperature` and `voltage`.
  - Other HA device classes are not mapped. The entity is a generic number with the HA unit.
  - HA `sound_pressure` is a measured sound level and isn't mapped to the Remote `audio_level` device class.
  - `duration` is only mapped with a unit supported by the Remote: `ms`, `s`, `min`, `h`, `d`, or without a unit.
  - The HA unit is always passed on, there is no unit conversion in the Remote. Home Assistant already converts the
    value to the configured unit, e.g. °F for temperatures.
  - Input number helpers support device classes from Home Assistant 2026.11. Counters don't have a device class.
- `set_value` is rounded to the step size and clamped to the current value range of the HA entity. A counter value is
  rounded to a multiple of the step size, as required by Home Assistant.
  - The `duration` parameter is ignored. Home Assistant doesn't support a transition time for these entities.
- `increment` and `decrement`:
  - Input number and counter entities use the native HA increment and decrement services, unless a different step size
    is requested.
  - HA number entities don't provide such services: the new value is calculated from the current value and sent with
    `set_value`. Quickly repeated commands are accumulated until Home Assistant reports the new value, for up to
    2 seconds after a command.

If the value range of a HA entity changes, for example when reconfiguring an input number helper or changing a unit, the
updated entity is sent to the Remote. Commands are always processed with the current value range from Home Assistant.

## Home Assistant Assist

Home Assistant Assist voice commands are supported with Remote Two/3 firmware release 2.8.1 and newer.

- [Using voice assistants](https://support.unfoldedcircle.com/hc/en-us/articles/24061019101596)
- [Home Assistant voice support](https://support.unfoldedcircle.com/hc/en-us/articles/24064298749724)

## Network requirements

- The [Home Assistant WebSocket API](https://www.home-assistant.io/integrations/websocket_api/) endpoint must be
  accessible by the Remote.
  - The default url is: `ws://homeassistant.local:8123/api/websocket`
- A direct connection without SSL (`ws://` connection) from the Remote to the Home Assistant API is recommended when
  used in same internal network.
  - We cannot provide support for custom installations with reverse proxy, SSL setups, changed endpoints or URLs.
  - Self-signed certificates are not supported and don’t work.
    - As a workaround the certificate validation can be disabled in the enhanced options of the setup flow. 
  - If only an SSL endpoint is exposed, then the `wss://` connection URL must be used in the integration!
    - Please note, that not all certificates or SSL setups seem to work.
    - It has been successfully tested with Let’s Encrypt certificates and a nginx reverse proxy.

## Home Assistant requirements

- A long-lived access token is required for the integration to connect to the Home Assistant server.
- Without the Unfolded Circle component, Home Assistant 2022.4 or newer is required. Some functions require a newer
  version, see [supported entities](#supported-home-assistant-entities).
- Very large Home Assistant setups require either to increase the message size or use the 3rd party HACS component.  
  Without the component, the list of available entities is read from Home Assistant in one message. This happens when
  the list is requested, for example in the web configurator, and no longer with each connection.  
  How to increase the message size:
  1. Start the Home Assistant integration setup in the web-configurator.
  2. Select the *Configure enhanced options* checkbox in the first screen and press *Next.*
  3. Increase the “Max. WebSocket frame size”.
  4. Save the new setting by finishing the setup.

## Usage

### Container Image

See [Docker image](./docker/README.md) for more information.

### Configuration

The Home Assistant server settings of the driver setup are written to `$UC_CONFIG_HOME/$UC_USER_CFG_FILENAME`.

All other settings are environment variables. None of them is required.

| Variable                     | Values               | Description |
|------------------------------|----------------------|-------------|
| UC_INTEGRATION_INTERFACE     | _IP address_         | The address to listen on. A host name such as `localhost` isn't supported.<br>Default: `0.0.0.0`, all IPv4 interfaces |
| UC_INTEGRATION_HTTP_PORT     | _port_               | The port to listen on.<br>Default: `8000` |
| UC_INTEGRATION_WEBSOCKET_TOKEN | _token_            | Token a Remote must authenticate with, for an [external integration](#external-integration).<br>Default: every Remote is accepted |
| UC_CONFIG_HOME               | _directory path_     | Configuration directory to save the user configuration from the driver setup.<br>Default: current directory |
| UC_USER_CFG_FILENAME         | _filename_           | JSON configuration filename for the user settings.<br>Default: `home-assistant.json` |
| UC_HASS_URL                  | _URL_                | Home Assistant WebSocket API URL. Used instead of the one from the driver setup. |
| UC_HASS_TOKEN                | _token_              | Home Assistant long-lived access token. Used instead of the one from the driver setup. |
| UC_DISABLE_CERT_VERIFICATION | `true` / `1`         | Disables certificate verification for the Home Assistant WS connection. Any other value doesn't disable it.<br>Default: not disabled |
| UC_SETUP_TIMEOUT             | _seconds_            | Driver setup flow timeout. `0` disables the timeout for an unlimited setup duration.<br>Default: `300` |
| UC_DISABLE_MDNS_PUBLISH      | `true` / `1`         | Disables mDNS service advertisement. Any other value doesn't disable it.<br>Default: not disabled |
| UC_MDNS_LOCAL_HOSTNAME       | _host name_          | Host name of the mDNS advertisement, see [external integration](#external-integration).<br>Default: `hass.local` |
| RUST_LOG                     | _log filter_         | Log level, also for each part of the driver, e.g. `info,intg_hass=debug`.<br>Default: `info` |
| UC_LOG_LEVEL                 | `trace` / `debug` / `info` / `warn` / `error` | Log level if `RUST_LOG` isn't set. |
| UC_API_MSG_TRACING           | `all` / `in` / `out` | Enables incoming and outgoing WS Integration-API message tracing. Requires log level `debug`.<br>Default: no tracing |
| UC_HASS_MSG_TRACING          | `all` / `in` / `out` | Enables incoming and outgoing Home Assistant WS message tracing. Requires log level `debug`.<br>Default: no tracing |

Access tokens and the values entered in the driver setup are not written to the log, also not with message tracing. The
traced messages contain the names and states of the entities.

On the Unfolded Remote device, the integration is configured for the embedded runtime environment with several environment
variables. Mainly `UC_DISABLE_MDNS_PUBLISH=true`, `UC_CONFIG_HOME` and some `UC_INTEGRATION_*` to listen on the local
interface only.

### External integration

The integration can run on another host, for example for a second Home Assistant server, with the
[container image](./docker/README.md) or the `Linux-x64` archive of a
[release](https://github.com/unfoldedcircle/integration-home-assistant/releases).

- The integration is advertised in the local network with mDNS, and the Remote connects to the advertised host name.
  If more than one integration runs in the same network, set a different `UC_MDNS_LOCAL_HOSTNAME` for each, for example
  `hass-office.local`. Otherwise, the host names can change after a restart.
- Every device in the network can connect to the integration. Set `UC_INTEGRATION_WEBSOCKET_TOKEN` to require a token, and
  enter the same token when adding the integration on the Remote.
- Only plain WebSocket connections (`ws://`) are supported. Use a reverse proxy for `wss://`.

## How to Build and Run

If you don't have Rust installed yet: <https://www.rust-lang.org/tools/install>

The repository is a Cargo workspace. The driver is the package `intg-hass` in [crates/intg-hass](crates/intg-hass). The
released driver, which it replaces, is in [crates/legacy](crates/legacy) until the
[migration](docs/sdk-migration/PLAN.md) is finished.

```shell
cargo build -p intg-hass
```

To start the integration driver:

```shell
cargo run -p intg-hass
```

The mDNS advertisement is an optional feature: add `--features mdns` to build it in. It is included in the container
image and the `Linux-x64` archive, but not in the integration on the Remote.

[tools/build-release.sh](tools/build-release.sh) builds the release executable in a container. It requires Docker.

## Test tools

`ha-test` and `voice-command` are CLI tools to troubleshoot the connection to Home Assistant from a PC. They run the
integration driver with a simulated Remote, therefore they use the exact same code & logic as the integration on the
Remote. The source code is in [crates/ha-tools](crates/ha-tools).

Linux and Windows x86 binaries are automatically built with a GitHub action and attached to
[GitHub releases](https://github.com/unfoldedcircle/integration-home-assistant/releases). On other systems they can be
built from source with `cargo build --release -p ha-tools`, as `sdk-ha-test` and `sdk-voice-command`.

The debug log including HA message communication is printed to the console. Both tools exit when they are done, at the
latest after 30 seconds. The exit code is `0` if everything worked, otherwise `1`.

### Parameters

The HA WebSocket URL and the long-lived access token can either be provided in a `home-assistant.json` file in the
current directory (see [home-assistant.json](crates/ha-tools/home-assistant.json) template), or through command line
parameters. The default URL is `ws://homeassistant.local:8123/api/websocket`.

| Parameter                    | Description                                                                                         |
|------------------------------|-----------------------------------------------------------------------------------------------------|
| `-u`, `--url`                | Home Assistant WebSocket API URL (overrides home-assistant.json)                                    |
| `-t`, `--token`              | Home Assistant long-lived access token (overrides home-assistant.json)                              |
| `--disable-cert-validation`  | Disable SSL certificate verification (overrides home-assistant.json)                                |
| `-c`, `--connection-timeout` | TCP connection timeout in seconds (overrides home-assistant.json)                                   |
| `-r`, `--request-timeout`    | Request timeout in seconds (overrides home-assistant.json)                                          |
| `--trace`, `--trace-level`   | Message tracing for HA server communication: `in`, `out`, `all` (default), `none`                   |
| `-a`, `--audio-file`         | `voice-command` only: WAV file containing the voice command. Default: `voice_command.wav`           |
| `-s`, `--speech-response`    | `voice-command` only: request a speech response from the Assist pipeline                            |

### ha-test

1. Connect to the HA server and authenticate with the token
2. Request the available entities, as a Remote does. Without the Unfolded Circle component, this reads all states with
   `get_states`.
3. Print the entities, as the Remote gets them
4. Disconnect

### voice-command

1. Connect to the HA server and authenticate with the token
2. Start a run of the preferred [Home Assistant Assist](#home-assistant-assist) pipeline
3. Send the audio of a WAV file as voice command. The file must be mono, 8 or 16 kHz, 16-bit signed PCM.
4. Print the events the Remote gets, for example the recognized text and the response

## Contributing

Please read [CONTRIBUTING.md](CONTRIBUTING.md) for details on how to contribute and submit pull requests to us.

## Versioning

We use [SemVer](http://semver.org/) for versioning. For the versions available, see the
[tags and releases on this repository](https://github.com/unfoldedcircle/integration-home-assistant/releases).

The major changes found in each new release are listed in the [changelog](./CHANGELOG.md) and
under the GitHub [releases](https://github.com/unfoldedcircle/integration-home-assistant/releases).

## License

This project is licensed under the [**Mozilla Public License 2.0**](https://choosealicense.com/licenses/mpl-2.0/).
See the [LICENSE](LICENSE) file for details.

### Project dependencies

The third-party software in the driver is listed with its licenses in
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md). See [CONTRIBUTING.md](CONTRIBUTING.md) for how the list is generated.
