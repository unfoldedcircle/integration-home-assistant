# Home-Assistant Integration for Remote Two/3 Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

_Changes in the next release_

### Added
- Media players: speaker groups. A Remote with a firmware that supports them can add and remove players, set the exact
  group, and see the group of a player. For the players of Music Assistant also the volume and mute state of the whole
  group, and moving the playback of one player to another.
- An external integration can require a token of the Remote: `UC_INTEGRATION_WEBSOCKET_TOKEN`.
- Cover entities: the Home Assistant device classes `door`, `gate` and `window` are passed on to the Remote. They were offered as a cover without a device class.
- Driver setup: the address and the access token are checked with a login to Home Assistant before they are stored. If it
  fails, the page is shown again with the reason. The settings can then be saved without a connection, e.g. while Home
  Assistant is off.
- The test tools `ha-test` and `voice-command` exit when they are done instead of after 30 seconds, and with an error code
  if something failed.
- Driver setup: texts and error messages in Danish, Dutch, Finnish, Hungarian, Italian, Norwegian, Polish, Portuguese,
  Slovak, Spanish and Swedish, and the missing ones in German and French.

### Fixed
- The mDNS advertisement of an external integration failed on most systems with `Error publishing mDNS service`.
- The `action` parameter of the media-player `play_media` command was ignored: "play next" and "add to queue" didn't enqueue the media item.
- An installation that was set up with driver version 0.2.0 to 0.5.0 gave up after 100 failed reconnect attempts to Home Assistant: the setup of these versions stored their default of 100 attempts. Stored 100 reconnect attempts are now read as unlimited, the default since version 0.5.1.
- The values a user enters in the driver setup, including the Home Assistant access token, are no longer written to the log with the log level `debug`.
- Home Assistant rejected a request for the entities with the error `id_reuse` if the Unfolded Circle component became available while the integration was connected: the integration closed the connection and reconnected. Requests are now sent with increasing message ids.
- Without the Unfolded Circle component in Home Assistant, its subscription messages are no longer sent with every entity subscription of the Remote. Home Assistant answered each of them with an `unknown_command` error.
- The toggle command of switch and light entities called the Home Assistant service `Toggle` instead of `toggle`. It worked because Home Assistant falls back to the lower-case service name.
- Light entities: the color temperature didn't work with a current Home Assistant version. The integration read and set it in mireds, which Home Assistant removed in the first half of 2026: the color temperature of a light was not shown, and a command setting it was rejected by Home Assistant, including a brightness sent with it. The color temperature is now read and set in Kelvin (requires Home Assistant 2022.11 or newer).
- Light entities: a color temperature command uses the color temperature range of the light instead of a fixed range for all lights ([#9](https://github.com/unfoldedcircle/integration-home-assistant/issues/9)).
- Media player: the `media_id` attribute was never set. It is now the content ID of the media in Home Assistant.
- Media player: a `play_media` command without a media type was refused by Home Assistant. It is now sent with an empty content type.
- Commands which Home Assistant refuses are now answered with an error instead of being reported as sent: a cover `position` command without a valid position, and `select_option` without an option. A cover position sent as a whole number in float format, e.g. `50.0`, is accepted.
- Voice assistant: a failed intent recognition or text-to-speech in Home Assistant is reported with the error codes `INTENT_FAILED` and `TTS_FAILED` instead of `UNEXPECTED_ERROR`.

### Changed
- The driver moves to the [Rust integration SDK](https://github.com/unfoldedcircle/integration-rust-sdk). Its test
  versions are the pre-releases `0.30.0-alpha.N`, with archives and a container image as before. The stored settings and the identifiers of the entities stay the same.
- Driver setup:
  - The expert settings follow the page for the address and the access token, instead of replacing it.
  - The connection to Home Assistant is kept until new settings are stored.
  - An expert setting that is out of range is reported. Stored settings above the range are limited, with a warning in the
    log.
  - A heartbeat interval of 0 turns the heartbeat off. It was replaced by the default when the driver started.
  - The settings to stay connected in standby and to limit the reconnect attempts are removed: the driver always
    disconnects when the Remote enters standby, and always reconnects without a limit. The environment variable
    `UC_HASS_RECONNECT_ATTEMPTS` has no effect.
  - `UC_SETUP_TIMEOUT`: a value that isn't a number is logged as an error, and the default of 300 seconds is used.
- The file with the stored settings is replaced as a whole. In a container, mount the configuration directory: a setup
  fails if only the file `home-assistant.json` is mounted. Only its owner can read the file.
- A command sent while the driver reconnects after a standby waits for the connection instead of failing.
- The availability of the Unfolded Circle component is no longer requested all the time while the driver is connected.
- Voice assistant:
  - A voice command right after a standby waits for the connection to Home Assistant instead of failing.
  - A session always ends with the event `finished` or `error`, also when the connection to Home Assistant is lost.
  - A command that Home Assistant refuses is reported with an `error` event instead of the answer to `voice_start`.
  - The speech recognition is cancelled if the Remote disconnects while the user is speaking.
  - A command without a time limit ends after 30 seconds. It was limited by Home Assistant to 300 seconds.
  - The name is available in all languages of the driver setup.
- An unknown entity command is answered with the code 501 instead of 400.
- Media player:
  - Changed features are sent at once.
  - The media position and duration are sent in whole seconds.
  - Without a media position, `media_position_updated_at` is not set. With a position but without a time in Home
    Assistant, it is the time the position was received.
  - A browsed media item without a title is shown with its identifier.
  - The former parameter `play_media_action` of `play_media` is no longer supported: use `action`.
- The container image also runs on 64-bit Arm computers, such as a Raspberry Pi 4 or a Mac with an Apple processor. It
  no longer has a shell.
- The read-only configuration file `configuration.yaml` is no longer read, neither from the working directory nor with
  the option `-c`. The option is still accepted.
- **Breaking change** for an external integration: secure WebSocket connections (`wss`) of the Remote are no longer
  supported. The variables `UC_INTEGRATION_HTTP_ENABLED`, `UC_INTEGRATION_HTTPS_ENABLED` and
  `UC_INTEGRATION_HTTPS_PORT` have no effect. Use a reverse proxy instead.
- At most 10 connections of Remotes are accepted at the same time.
- The log is written to the standard output, or to the systemd journal. In the variable `RUST_LOG` the driver is called
  `intg_hass` instead of `uc_intg_hass`. The log level can also be set with `UC_LOG_LEVEL`.
- Message tracing with `UC_API_MSG_TRACING` no longer shows access tokens and the values entered in the driver setup.
- The build features `zeroconf` and `mdns-sd` for the mDNS advertisement are replaced by the feature `mdns`.
- The environment variable `UC_INTEGRATION_INTERFACE` takes an IP address only. With a host name such as `localhost`
  the driver ends with an error: use `127.0.0.1`.
- The test tools `ha-test` and `voice-command` are no longer built for macOS: the GitHub macOS runners are unreliable. They can still be built from source.
- Development: plan work with OpenSpec and Architecture Decision Records.
- Update the `uc_api` crate to 0.27.1. The driver reports this version as its API version.
- Media player: `media_position_updated_at` is converted from the clock of the Home Assistant server to the clock of
  the host the integration is running on. The media position shown on the Remote is no longer off by the difference
  of the two clocks. The clock difference is learned from the Home Assistant events; until the first event arrives,
  the timestamp is passed on as before.
- **Breaking change**: without the Unfolded Circle component, Home Assistant 2022.4 or newer is required. With an older
  one the connection ends with an error in the log that names the version.
- Without the Unfolded Circle component:
  - The driver only gets the changes of the entities the Remotes use, and reads only these after a standby, instead of
    all entities of Home Assistant. The states are there faster after a wake-up, and this no longer depends on the size
    of the installation.
  - All entities are read when the list of available entities is requested, for example in the web configurator.
  - A new or removed entity that no Remote uses shows with the next reload of the available entities, not at once.
  - A changed display precision can show a moment after the states of a wake-up.
- A command that wakes the Remote is sent as soon as Home Assistant has accepted the access token.

---

## v0.20.0 - 2026-12-08
### Fixed
- Media browsing and global media search  ([#139](https://github.com/unfoldedcircle/integration-home-assistant/pull/139)).
  - Media search works now for global media sources like Home Assistant radio stations and own media files.
  - Ensure that the media id and type are always set for media browsing ([#138](https://github.com/unfoldedcircle/integration-home-assistant/issues/138)).
  - Filter additional non-music sources for media browsing.
  - Filter empty media thumbnail URLs to avoid potential UI errors.

### Changed
- New WebSocket client implementation for the Home Assistant connection ([#137](https://github.com/unfoldedcircle/integration-home-assistant/pull/137)).
- Update dependencies and GitHub Actions.
- Update contribution guidelines.

## v0.19.2 - 2026-11-22
### Fixed
- Populate state attribute for button entities ([#129](https://github.com/unfoldedcircle/integration-home-assistant/pull/125), [tracker#837](https://github.com/unfoldedcircle/feature-and-bug-tracker/issues/837)).

## v0.19.1 - 2026-11-16
### Added
- Sensor device classes `timestamp`, `date` and `duration` for Home Assistant sensors with the `timestamp`, `uptime`, `date` and `duration` device classes. The Remote can format these values as a date, time or time span, instead of showing the raw value ([#125](https://github.com/unfoldedcircle/integration-home-assistant/pull/125)).
- Sensor text values are translated like in Home Assistant, in the language of the Remote. E.g. the state `returning_home` of a vacuum status sensor is shown as `Returning home`. A value without a translation in Home Assistant is shown as before ([#126](https://github.com/unfoldedcircle/integration-home-assistant/pull/126)).

### Changed
- Monetary sensors without a display precision in Home Assistant are shown with 2 decimal places, e.g. `0.04 CHF` instead of `0.0431179733276392 CHF`.

## v0.19.0 - 2026-11-05
### Added
- Number entity support for Home Assistant number, input number and counter entities ([#119](https://github.com/unfoldedcircle/integration-home-assistant/pull/119)).
- Sensor display precision from Home Assistant as `decimals` option ([#85](https://github.com/unfoldedcircle/integration-home-assistant/issues/85), [#120](https://github.com/unfoldedcircle/integration-home-assistant/pull/120)).

### Fixed
- Explicitly nullify missing media attributes to clear stale data. Contributed by @matteoraf, thanks! ([#106](https://github.com/unfoldedcircle/integration-home-assistant/pull/106)).

### Changed
- Update dependencies.

## v0.18.0 - 2026-10-28
### Fixed
- Home Assistant connection handling ([#39](https://github.com/unfoldedcircle/integration-home-assistant/issues/39), analysis in [#97](https://github.com/unfoldedcircle/integration-home-assistant/pull/97), [#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)):
  - A second connect request during a running connection attempt started a second HA client. This could happen after standby / wake, or when the remote sent a `connect` event while the driver was still connecting.
  - A connection which closed before authentication and event subscription completed was ignored and no reconnection was scheduled. The driver remained in the `CONNECTING` state.
  - An in-flight connection attempt was not invalidated by a disconnect request (standby, setup flow) and could establish the connection afterwards.
  - Reconnect backoff is now reset after a fully established connection and applied when the connection is closed before being usable.
- HA requests are only forwarded to the HA client after authentication and event subscription ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Respond with an error to `entity_command` requests if the HA connection is not available, instead of not responding at all ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Browse and search media requests time out after 10 seconds if Home Assistant doesn't respond ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Entity events are no longer dropped if an internal message queue is temporarily full ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Custom label and unit options of unsupported sensor device classes were not set ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- The cached `available_entities` response was sent twice ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Panic when the remote's `version` response has no payload, or an entity id without a domain separator is used in a button command ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Replace deprecated PEM reader dependency. Contributed by @henrikwidlund, thanks! ([#102](https://github.com/unfoldedcircle/integration-home-assistant/pull/102)).
- Advertise media duration and position for Home Assistant players that do not support seeking. Contributed by @JackJPowell, thanks! ([#105](https://github.com/unfoldedcircle/integration-home-assistant/pull/105)).

### Changed
- The `uc-intg-hass` binary uses the library crate instead of compiling all modules a second time ([#100](https://github.com/unfoldedcircle/integration-home-assistant/pull/100)).
- Pin Docker image in CI ([#101](https://github.com/unfoldedcircle/integration-home-assistant/pull/101)).
- Pin Rust toolchain to 1.98.1 ([#113](https://github.com/unfoldedcircle/integration-home-assistant/pull/113)).
- Add Dependabot cargo update support ([#114](https://github.com/unfoldedcircle/integration-home-assistant/pull/114)).
- Update dependencies and GitHub build actions ([#109](https://github.com/unfoldedcircle/integration-home-assistant/pull/109), [#110](https://github.com/unfoldedcircle/integration-home-assistant/pull/110), [#111](https://github.com/unfoldedcircle/integration-home-assistant/pull/111), [#112](https://github.com/unfoldedcircle/integration-home-assistant/pull/112), [#115](https://github.com/unfoldedcircle/integration-home-assistant/pull/115), [#118](https://github.com/unfoldedcircle/integration-home-assistant/pull/118)).

## v0.17.0 - 2026-09-15
### Changed
- Driver setup flow timeout `UC_SETUP_TIMEOUT` can be disabled with value `0` for an unlimited setup duration ([#98](https://github.com/unfoldedcircle/integration-home-assistant/pull/98)).
- Pin GitHub Actions to commit hashes ([#99](https://github.com/unfoldedcircle/integration-home-assistant/pull/99)).
- Update dependencies.

## v0.16.4 - 2026-04-07
### Fixed
- Ignore browse and search media items without a title ([#93](https://github.com/unfoldedcircle/integration-home-assistant/pull/93)).

### Changed
- Filter out non-playable media content ids ([#94](https://github.com/unfoldedcircle/integration-home-assistant/pull/94)).
- Update dependencies.

## v0.16.3 - 2026-03-19
### Fixed
- play_media_action attribute for play media action feature ([#92](https://github.com/unfoldedcircle/integration-home-assistant/pull/92)).

## v0.16.2 - 2026-03-18
### Changed
- Lax boolean parsing for HA browse media responses ([#91](https://github.com/unfoldedcircle/integration-home-assistant/pull/91)).
- Update dependencies and GitHub build actions.

## v0.16.1 - 2026-03-16
### Changed
- Extend media-player functionality with PlayMedia actions ([#89](https://github.com/unfoldedcircle/integration-home-assistant/pull/89)).

## v0.16.0 - 2026-03-06
### Added
- Media browsing, searching and playing media items for media-player entity ([#88](https://github.com/unfoldedcircle/integration-home-assistant/pull/88)).
### Changed
- Bump rust-version to 1.88.0 and update dependencies ([#87](https://github.com/unfoldedcircle/integration-home-assistant/pull/87)).

## v0.15.0 - 2026-01-13
### Added
- Select entity and input select support ([#83](https://github.com/unfoldedcircle/integration-home-assistant/pull/83)).

## v0.14.1 - 2025-12-02
### Fixed
- Voice assistant entity state updates and setting the correct "response_speech" attribute.

## v0.14.0 - 2025-11-29
### Added
- Assist support with the new voice_assistant entity ([#78](https://github.com/unfoldedcircle/integration-home-assistant/pull/78)).

### Changed
- Remove the 'v'-prefix from the version information.
- Replace deprecated actix-web-actors with actix-ws ([#77](https://github.com/unfoldedcircle/integration-home-assistant/pull/77)).

## v0.13.1 - 2025-09-11
### Fixed
- Docker image build with updated GitHub actions.

## v0.13.0 - 2025-09-11
### Added
- Expert option to disable certificate validation of the Home Assistant WebSocket server connection ([#71](https://github.com/unfoldedcircle/integration-home-assistant/pull/71)).

### Fixed
- Initial setup with a wss:// Home Assistant URL or switching from ws to wss doesn't require a reboot anymore ([#73](https://github.com/unfoldedcircle/integration-home-assistant/pull/73)).
- Report the correct integration version without the "-dirty" suffix if it was built with a clean codebase.
- Only report the documented sensor states `ON`, `UNAVAILABLE` and `UNKNOWN`.

### Breaking changes
- The mapping of binary sensors has changed to better represent them on the user interface ([#74](https://github.com/unfoldedcircle/integration-home-assistant/pull/74)):
    - The device class is now set to `binary` instead of `custom`.
    - The Home Assistant device class is stored in the `unit` attribute.
    - The `value` attribute is no longer a boolean, but contains the `on` and `off` sensor text values from Home Assistant.

### Changed
- Rustls upgrade to 0.23 with system certificate verifier ([#73](https://github.com/unfoldedcircle/integration-home-assistant/pull/73)).
- Update Rust crates and cross-compile toolchain ([#73](https://github.com/unfoldedcircle/integration-home-assistant/pull/73)).

## v0.12.2 - 2025-04-17
### Added
- Propagate media player attribute `media_position_updated_at` ([feature-and-bug-tracker#443](https://github.com/unfoldedcircle/feature-and-bug-tracker/issues/443)).

### Fixed
- Media player `media_type` attribute value should be upper case to match entity documentation.
### Changed
- update README and driver description ([#67](https://github.com/unfoldedcircle/integration-home-assistant/pull/67)).

## v0.12.1 - 2025-02-17
### Fixed
- Docker image build regression in v0.12.0 ([#65](https://github.com/unfoldedcircle/integration-home-assistant/pull/65)).

## v0.12.0 - 2024-12-13
### Added
- Available entities mode with HA component: get states will retrieve only available entities from HA component instead of all entities in HA. Contributed by @albaintor, thanks! ([#62](https://github.com/unfoldedcircle/integration-home-assistant/pull/62)).

## v0.11.0 - 2024-09-27
### Added
- Automatic configuration and setup through the [Unfolded Circle for Home Assistant component](https://github.com/JackJPowell/hass-unfoldedcircle). In cooperation with @albaintor and @JackJPowell, thanks! ([#60](https://github.com/unfoldedcircle/integration-home-assistant/pull/60)).
  - Please note that the autoconfiguration feature in the Home Assistant component is still under development at the time of this release.
### Fixed
- Avoid initial failed Home Assistant login attempt with default HA server url and empty access token.

## v0.10.0 - 2024-08-24
### Added
- Initial support for the [Unfolded Circle for Home Assistant component](https://github.com/JackJPowell/hass-unfoldedcircle) for optimized message communication. Contributed by @albaintor, thanks! ([#58](https://github.com/unfoldedcircle/integration-home-assistant/pull/58))

### Changed
- Update uc_api crate to latest 0.12.0 version.

## v0.9.0 - 2024-04-10
### Added
- Remote-entity support ([#23](https://github.com/unfoldedcircle/integration-home-assistant/issues/23)).

## v0.8.2 - 2024-03-04
### Changed
- Update uc-api to 0.9.3 for new media-player features (currently not used for Home Assistant).
- Update Rust crates.

## v0.8.1 - 2024-02-27
### Fixed
- driver_version response field.

## v0.8.0 - 2024-02-16
### Added
- Option to disconnect from HA when device enters standby ([#50](https://github.com/unfoldedcircle/integration-home-assistant/issues/50)).
### Changed
- Update Rust crates.

## v0.7.0 - 2024-02-05
### Added
- Home Assistant WebSocket API connection test tool.
### Fixed
- Extract and convert color information from received HA light entities to follow external color changes. Supported color models: xy, hs, rgb ([#7](https://github.com/unfoldedcircle/integration-home-assistant/issues/7)).
- Connection timeout setting was used as request timeout. TCP connection timeout was always set to 5 seconds ([#47](https://github.com/unfoldedcircle/integration-home-assistant/issues/47)).
- Connection state handling in initial setup to avoid restart ([#43](https://github.com/unfoldedcircle/integration-home-assistant/issues/43)).
### Changed
- Immediately close HA WS connection in case of a protocol error.

## v0.6.1 - 2024-01-04
### Fixed
- Reconnection logic regression introduced in v0.6.0

## v0.6.0 - 2024-01-03
### Fixed
- Reconnect to HA server after driver reconfiguration ([#36](https://github.com/unfoldedcircle/integration-home-assistant/issues/36)).
- Improved reconnection logic to prevent multiple connections.

### Changed
- Use Ping-Pong API messages as defined in the HA WebSocket API by default instead of WebSocket ping frames.

## v0.5.1 - 2023-12-17
### Fixed
- Allow unlimited reconnection ([#35](https://github.com/unfoldedcircle/integration-home-assistant/issues/35)).

## v0.5.0 - 2023-11-15
### Added
- Map scenes to push buttons ([#29](https://github.com/unfoldedcircle/integration-home-assistant/issues/29)).

### Changed
- Rename media-player `select_sound_mode` command parameter ([feature-and-bug-tracker#165](https://github.com/unfoldedcircle/feature-and-bug-tracker/issues/165)).
- Update dependencies, including rustls 0.21.

## v0.4.0 - 2023-09-13
### Added
- Allow to use HA Scripts as Button Entity.

## v0.3.0 - 2023-07-17
### Added
- option to use zeroconf library for mDNS advertisement instead of mdns-sd
- new media player features:
  - Add support for input source and sound mode selection.
  - Propagate entity states `standby` and `buffering`.

## v0.2.1 - 2023-05-25
### Fixed
- mdns-sd workaround for mDNS query flooding

## v0.2.0 - 2023-03-28
### Added
- mDNS announcement and `get_driver_metadata` message implementation.
- driver setup flow with main & advanced configuration settings.
- initial TLS WebSocket client and server support.
