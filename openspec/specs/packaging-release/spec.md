# packaging-release Specification

## Purpose

A release of the driver is more than its executable: archives for the Remote and for a Linux
host, a container image, two test tools, and a version that tells which commit was built. This
capability defines what is built, what each archive and the image hold, how a build and a
release are named, and what a release tag publishes. It is what an operator of an external
driver, a maintainer of the Remote firmware and a user of the container image rely on. The
settings of the running driver are defined by `driver-runtime`, the stored configuration by
`driver-configuration`.

## Requirements

### Requirement: The driver runs on the Remote and as an external driver

The driver SHALL be usable on a Remote without an installation by the user: it is included in
the firmware of the Remote. The same driver SHALL be usable as an external driver on another
host, from the archive for Linux or from the container image.

#### Scenario: User of a Remote

- **WHEN** a user of a Remote wants to use Home Assistant
- **THEN** the driver is on the Remote already and only has to be set up

#### Scenario: External driver

- **WHEN** an operator starts the container image on a Linux host
- **THEN** a Remote can use that driver as an external driver

### Requirement: A release is a tag with the version of the package

A release SHALL be a git tag `vX.Y.Z`, where `X.Y.Z` is the version of the package manifest and
follows semantic versioning. The tagging tool of the repository SHALL refuse a version that is
not three numbers, one that differs from the version of the manifest, and a tag that exists. It
SHALL create the tag with a message that lists the changes since the tag before, and push it
only after the maintainer confirmed it.

#### Scenario: Version of the manifest

- **GIVEN** the package manifest has the version 0.20.0
- **WHEN** a maintainer runs the tagging tool with `0.20.0` and confirms
- **THEN** the tag `v0.20.0` is created with the list of changes and pushed

#### Scenario: Another version than the manifest

- **GIVEN** the package manifest has the version 0.20.0
- **WHEN** a maintainer runs the tagging tool with `0.21.0`
- **THEN** the tool ends with an error and creates no tag

### Requirement: The version of a build names its commit

The version of an executable SHALL be derived, when it is built, from the nearest tag among
the ancestors of the built commit that starts with `v` and a digit: for the tagged commit the
tag without `v`; for a later commit the same, followed by the number of commits since the tag
and the short commit identifier.

#### Scenario: Release commit

- **WHEN** the commit with the tag `v0.20.0` is built
- **THEN** the version of the executable is `0.20.0`

#### Scenario: Commits after a release

- **WHEN** the commit `969f316`, 13 commits after the tag `v0.20.0`, is built
- **THEN** the version of the executable is `0.20.0-13-g969f316`

### Requirement: A build with uncommitted changes or without a tag is told by its version

The version SHALL end with `-dirty` when tracked files had uncommitted changes at the build.
Without a tag to derive it from, the version SHALL be the short commit identifier. Without git
it SHALL be the version of the package manifest followed by `-non-git`.

#### Scenario: Uncommitted changes

- **WHEN** the commit `969f316`, 13 commits after the tag `v0.20.0`, is built with a changed source file that is not committed
- **THEN** the version of the executable is `0.20.0-13-g969f316-dirty`

#### Scenario: Source archive without git

- **WHEN** the driver is built from a copy of the source without a git repository, with the manifest version 0.20.0
- **THEN** the version of the executable is `0.20.0-non-git`

### Requirement: The driver metadata holds the date of the release

The metadata of the driver SHALL hold `release_date`, the date of the release in the form
`YYYY-MM-DD`. A build between two releases SHALL hold the date of the release before it.

#### Scenario: Release 0.20.0

- **WHEN** a Remote asks the driver of release 0.20.0 for its metadata
- **THEN** `release_date` is `2026-12-08`

### Requirement: The driver is built for the Remote and for Linux x86-64

Every build SHALL produce the driver for two targets: for the Remote, as a 64-bit Arm Linux
executable built with the cross toolchain of the Remote and tuned for its `cortex-a55`
processor, and for Linux on x86-64. Both SHALL be release builds without debug symbols.

#### Scenario: Build of a release

- **WHEN** the tag `v0.20.0` is built
- **THEN** there is one driver executable for the Remote and one for Linux x86-64

### Requirement: The advertisement on the network is chosen when the driver is built

The driver SHALL be buildable in three ways: without an advertisement on the network, which is
the default; with the advertisement through the service of the operating system, the build
feature `zeroconf`; and with a built-in advertisement, the build feature `mdns-sd`. The
executable for Linux x86-64 of a build SHALL have the built-in advertisement, the one for the
Remote none. What is advertised is defined by `driver-runtime`.

#### Scenario: Executable for the Remote

- **WHEN** the driver of a release runs on a Remote
- **THEN** it does not advertise itself on the network

#### Scenario: Executable for Linux

- **WHEN** the driver of the Linux x86-64 archive runs with its default settings
- **THEN** it advertises itself on the network

### Requirement: A driver archive is named by version and target

The driver for a target SHALL be published as the archive
`uc-intg-hass-<version>-<target>.tar.gz`. `<version>` SHALL be the version of the build with the
`v` of its tag, and `<target>` SHALL be `UCR2` for the Remote and `Linux-x64` for Linux x86-64.

#### Scenario: Archives of a release

- **WHEN** the tag `v0.20.0` is built
- **THEN** the archives are `uc-intg-hass-v0.20.0-UCR2.tar.gz` and `uc-intg-hass-v0.20.0-Linux-x64.tar.gz`

### Requirement: A driver archive holds the executable and its version

A driver archive SHALL hold, at its top level, the executable `uc-intg-hass` with its file
permissions and the text file `version.txt`. The metadata of the driver SHALL be part of the
executable: the archive SHALL hold no `driver.json`.

#### Scenario: Content of the archive for the Remote

- **WHEN** the archive `uc-intg-hass-v0.20.0-UCR2.tar.gz` is unpacked
- **THEN** it gives the executable `uc-intg-hass` and `version.txt`, and no `driver.json`

### Requirement: The version file names the version and the time of the build

`version.txt` SHALL hold the line `VERSION=` with the version as in the name of the archive, and
the line `TIMESTAMP=` with the time of the build in the form `YYYYMMDD_HHMMSS`. In the archive
for the Remote it SHALL also hold the line `TOOLCHAIN=aarch64-unknown-linux-gnu`.

#### Scenario: Version file of a release

- **WHEN** `version.txt` of the archive `uc-intg-hass-v0.20.0-Linux-x64.tar.gz` is read
- **THEN** it holds `VERSION=v0.20.0` and a `TIMESTAMP` line, and no `TOOLCHAIN` line

### Requirement: The test tools are built for Linux, Windows and macOS

Every build SHALL produce the two command-line tools `ha-test` and `voice-command` for Linux,
Windows and macOS, in the archives `ha-test_Linux-x64.tar.gz`, `ha-test_Windows-x64.zip` and
`ha-test_macOS-x64.tar.gz`. Each archive SHALL hold both tools and `home-assistant.json`, a
template of the configuration file the tools read.

#### Scenario: Tools for Windows

- **WHEN** the archive `ha-test_Windows-x64.zip` of a release is unpacked
- **THEN** it gives `ha-test.exe`, `voice-command.exe` and `home-assistant.json`

### Requirement: ha-test checks the connection to Home Assistant from a computer

`ha-test` SHALL connect to Home Assistant as the driver does: authenticate with the token,
subscribe to the state changes, ask for the entity states and disconnect, writing its log with
the exchanged messages to the console. It SHALL take the address and the token from
`home-assistant.json` in the working directory, in the stored format of `driver-configuration`,
and from the options `-u` and `-t`, which come first.

#### Scenario: Address and token as options

- **WHEN** a user runs `ha-test -u ws://ha.example.com:8123/api/websocket -t` with a token
- **THEN** the tool connects to that address with that token and prints the messages it exchanges

#### Scenario: No token

- **GIVEN** no `home-assistant.json` in the working directory
- **WHEN** a user runs `ha-test` without the option `-t`
- **THEN** the tool does not connect and ends with an error

### Requirement: The options of ha-test set the connection and the tracing

Besides `-u` and `-t`, `ha-test` SHALL take `-c` for the connection timeout and `-r` for the
request timeout, both in seconds, `--disable-cert-validation` to accept any certificate, and
`--trace` with `in`, `out`, `all` or `none` for the messages that are written, `all` when it is
not given. `--help` SHALL list the options and `--version` the version of the build.

#### Scenario: Only received messages

- **WHEN** a user runs `ha-test` with `--trace in`
- **THEN** the tool writes the messages it receives from Home Assistant and not those it sends

### Requirement: voice-command sends a recorded voice command to Home Assistant

`voice-command` SHALL send the audio of a WAV file, mono with 16 kHz and 16-bit signed samples,
to Home Assistant as a voice command of the driver, and write what Home Assistant answers. The
file SHALL be `voice_command.wav`, or the one the option `--audio-file` names. It SHALL take the
address, the token, the timeouts, the certificate validation and the tracing as `ha-test` does,
and the option `--speech-response` to ask for a spoken answer.

#### Scenario: Voice command from a file

- **WHEN** a user runs `voice-command --audio-file lights_on.wav` with the address and the token of a Home Assistant server
- **THEN** the tool sends the audio of that file through an Assist pipeline and writes the events of Home Assistant

### Requirement: A release tag publishes a release with all archives

For a tag `vX.Y.Z` the build SHALL publish a release of the repository under that tag, not
marked as a pre-release, with the two driver archives, the three archives of the test tools and
the hash file, and with release notes generated from the changes since the release before.

#### Scenario: Release 0.20.0

- **WHEN** the tag `v0.20.0` has been built
- **THEN** the release `v0.20.0` holds `uc-intg-hass-v0.20.0-UCR2.tar.gz`, `uc-intg-hass-v0.20.0-Linux-x64.tar.gz`, the three `ha-test` archives and `uc-intg-hass.hash`

### Requirement: The hash file lists the archives of a release

The file `uc-intg-hass.hash` of a release or a development build SHALL hold one line for each
of its archives: the word `sha256`, the SHA-256 hash of the archive and its file name.

#### Scenario: Checking a download

- **WHEN** a user calculates the SHA-256 hash of a downloaded archive of a release
- **THEN** it equals the hash on the line of that archive in `uc-intg-hass.hash`

### Requirement: A change on the main branch publishes a development build

For every build of the main branch that is not a release tag, the build SHALL replace the
pre-release "Development Build" with the tag `latest`. Its archives SHALL be those of a release
with the time of the build, `-YYYYMMDD_HHMMSS`, added to each name, and the hash file. Its notes
SHALL hold the changes since the last release.

#### Scenario: Build after a merge

- **WHEN** the commit `969f316`, 13 commits after `v0.20.0`, is built on the main branch at 10:39:23 on 2026-12-23
- **THEN** the pre-release `latest` holds `uc-intg-hass-v0.20.0-13-g969f316-UCR2-20261223_103923.tar.gz` and no archive of the build before

### Requirement: Nothing is published when the tests fail

The archives, the release, the development build and the container image SHALL only be made
when the tests and the lints of the driver passed for the built commit.

#### Scenario: Failing test on the main branch

- **WHEN** a commit with a failing test reaches the main branch
- **THEN** the development build stays the one of the commit before

### Requirement: A release publishes the container image

For a release tag, and only then, the build SHALL publish the container image
`unfoldedcircle/integration-hass` for Linux on x86-64, with the tags `latest` and the version
`X.Y.Z` without `v`. A build of the main branch SHALL NOT publish an image.

#### Scenario: Image of a release

- **WHEN** the tag `v0.20.0` has been built
- **THEN** `unfoldedcircle/integration-hass:0.20.0` and `unfoldedcircle/integration-hass:latest` are that release

#### Scenario: Development build

- **WHEN** a commit is merged into the main branch
- **THEN** the tag `latest` of the image stays the last release

### Requirement: The image runs the Linux executable of the release as an unprivileged user

The image SHALL hold the content of the archive for Linux x86-64 of the release in `/app`, on a
Debian 12 base with the certificate authorities of the system. A container SHALL start
`/app/uc-intg-hass` with `/app` as its working directory, as the user with the identifier
10000, not as root.

#### Scenario: Start of a container

- **WHEN** a container of the image is started without a command
- **THEN** the driver of the release runs as user 10000

### Requirement: The image keeps the configuration in the volume /config

The image SHALL set `UC_CONFIG_HOME` to `/config`, declare `/config` as a volume that user
10000 can write, and declare the ports 8000 and 9443. A directory of the host that is mounted
at `/config` has to be writable for user 10000.

#### Scenario: Setup survives a new container

- **GIVEN** a container with a named volume at `/config`, whose driver was set up
- **WHEN** the container is replaced by one of a newer release with the same volume
- **THEN** the driver is configured as before, as `driver-configuration` defines

### Requirement: The image is labelled with its version and revision

The image SHALL carry the labels of the Open Container Initiative for the time it was built, in
UTC, the version as in `version.txt` of the archive, the commit identifier as revision, and a
title, a description, a vendor and the address of the image.

#### Scenario: Labels of a release

- **WHEN** the labels of `unfoldedcircle/integration-hass:0.20.0` are read
- **THEN** `org.opencontainers.image.version` is `v0.20.0`, and `org.opencontainers.image.revision` names the commit that was built

### Requirement: The build uses one pinned compiler version

The repository SHALL name the version of the Rust toolchain the driver is built with, and a
build on a developer's computer and the builds of the releases SHALL use that version.

#### Scenario: Local build

- **WHEN** a developer builds the driver in a checkout with the toolchain manager of Rust
- **THEN** the build uses the version the repository names, 1.98.1 at the time of this baseline

### Requirement: The licences of the dependencies can be reported

The driver SHALL be licensed under the Mozilla Public License 2.0. The repository SHALL hold
what is needed to generate a report of the licences of all dependencies of the driver, as HTML
or as Markdown, and the list of licences that are accepted for a dependency.

#### Scenario: New dependency

- **WHEN** a contributor adds a dependency and generates the licence report
- **THEN** the report lists the dependency with its licence

### Requirement: Changed dependencies are checked for known vulnerabilities

Each change of the dependencies on the main branch SHALL be checked against the advisory
database of the Rust ecosystem, and the check SHALL fail for a dependency with a known
vulnerability.

#### Scenario: Vulnerable dependency

- **WHEN** a change of the lock file with a dependency that has a published advisory reaches the main branch
- **THEN** the security audit of that commit fails
