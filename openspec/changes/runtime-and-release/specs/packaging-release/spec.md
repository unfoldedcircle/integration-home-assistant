# Spec Delta

## ADDED Requirements

### Requirement: The test tools end when they are done

`ha-test` SHALL end when it has the entity states, and `voice-command` with the end of the voice command, both with the exit code 0. After a failure, or when they are not done after 30 seconds, they SHALL end with the exit code 1.

#### Scenario: Server that cannot be reached

- **WHEN** a user runs `ha-test` with the address of a computer that is off
- **THEN** the log names the reason, and the tool ends with the exit code 1 after 30 seconds

## MODIFIED Requirements

### Requirement: The advertisement on the network is chosen when the driver is built

The driver SHALL be buildable in two ways: without an advertisement on the network, which is the default, and with it, the build feature `mdns`. The executable for Linux of a build and the one in the container image SHALL have the advertisement, the one for the Remote SHALL NOT. What is advertised is defined by `driver-runtime`.

#### Scenario: Executable for the Remote

- **WHEN** the driver of a release runs on a Remote
- **THEN** it does not advertise itself on the network

#### Scenario: Executable for Linux

- **WHEN** the driver of the Linux x86-64 archive runs with its default settings
- **THEN** it advertises itself on the network

### Requirement: ha-test checks the connection to Home Assistant from a computer

`ha-test` SHALL connect to Home Assistant as the driver does: authenticate with the token, subscribe to the state changes, ask for the entity states and disconnect, writing its log with the exchanged messages to the console. It SHALL take the address and the token from `home-assistant.json` in the working directory, in the stored format of `driver-configuration`, and from the options `-u` and `-t`, which come first.

#### Scenario: Address and token as options

- **WHEN** a user runs `ha-test -u ws://ha.example.com:8123/api/websocket -t` with a token
- **THEN** the tool connects to that address with that token, prints the messages it exchanges, and ends with the exit code 0

#### Scenario: No token

- **GIVEN** no `home-assistant.json` in the working directory
- **WHEN** a user runs `ha-test` without the option `-t`
- **THEN** the tool does not connect and ends with an error

### Requirement: voice-command sends a recorded voice command to Home Assistant

`voice-command` SHALL send the audio of a WAV file, mono with 8 or 16 kHz and 16-bit signed samples, to Home Assistant as a voice command of the driver, and write what Home Assistant answers. The file SHALL be `voice_command.wav`, or the one the option `--audio-file` names. It SHALL take the address, the token, the timeouts, the certificate validation and the tracing as `ha-test` does, and the option `--speech-response` to ask for a spoken answer.

#### Scenario: Voice command from a file

- **WHEN** a user runs `voice-command --audio-file lights_on.wav` with the address and the token of a Home Assistant server
- **THEN** the tool sends the audio of that file through an Assist pipeline and writes the events of Home Assistant

### Requirement: A pre-release tag publishes a pre-release only

For a tag of a pre-release the build SHALL publish a release marked as a pre-release, with the two driver archives, the two archives of the test tools and the hash file, and the container image with the version as its only tag. The newest release, the development build and the image `latest` SHALL stay as they are.

#### Scenario: First pre-release

- **WHEN** the tag `v0.30.0-alpha.1` has been built
- **THEN** the pre-release holds `uc-intg-hass-v0.30.0-alpha.1-UCR2.tar.gz`, `uc-intg-hass-v0.30.0-alpha.1-Linux-x64.tar.gz`, `ha-test_Linux-x64.tar.gz`, `ha-test_Windows-x64.zip` and `uc-intg-hass.hash`

#### Scenario: Image of a pre-release

- **WHEN** the tag `v0.30.0-alpha.1` has been built
- **THEN** `unfoldedcircle/integration-hass:0.30.0-alpha.1` is that build, and `unfoldedcircle/integration-hass:latest` is still the last release

### Requirement: The image keeps the configuration in the volume /config

The image SHALL set `UC_CONFIG_HOME` to `/config`, declare `/config` as a volume that user 10000 can write, and declare the port 8000. A directory of the host that is mounted at `/config` has to be writable for user 10000.

#### Scenario: Setup survives a new container

- **GIVEN** a container with a named volume at `/config`, whose driver was set up
- **WHEN** the container is replaced by one of a newer release with the same volume
- **THEN** the driver is configured as before, as `driver-configuration` defines
