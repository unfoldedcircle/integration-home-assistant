# Spec Delta

## ADDED Requirements

### Requirement: The build of a tag that differs from the manifest fails

A build of a tag SHALL fail, and publish nothing, when the tag without `v` is not the version of
the manifest of the driver.

#### Scenario: Tag pushed by hand

- **GIVEN** the manifest of the driver has the version `0.30.0-alpha.1`
- **WHEN** the tag `v0.30.0-alpha.2` is pushed
- **THEN** the build fails, and there is no release and no image of that tag

### Requirement: A pre-release takes the place of the released driver

A pre-release of the driver on the SDK SHALL have a tag `v0.30.0-alpha.N`, `v0.30.0-beta.N` or
`v0.30.0-rc.N`, and the driver identifier `hass` and the name `Home Assistant` of the released
driver.

#### Scenario: Metadata of a pre-release

- **WHEN** a Remote asks the running pre-release `v0.30.0-alpha.1` for its metadata
- **THEN** the identifier is `hass`, the name `Home Assistant` and the version `0.30.0-alpha.1`

### Requirement: A pre-release tag publishes a pre-release only

For a tag of a pre-release the build SHALL publish a release marked as a pre-release, with the two
driver archives and the hash file, and the container image with the version as its only tag. The
newest release, the development build and the image `latest` SHALL stay as they are. Until
the test tools are built from the new workspace, a pre-release SHALL hold none.

#### Scenario: First pre-release

- **WHEN** the tag `v0.30.0-alpha.1` has been built
- **THEN** the pre-release holds `uc-intg-hass-v0.30.0-alpha.1-UCR2.tar.gz`, `uc-intg-hass-v0.30.0-alpha.1-Linux-x64.tar.gz` and `uc-intg-hass.hash`

#### Scenario: Image of a pre-release

- **WHEN** the tag `v0.30.0-alpha.1` has been built
- **THEN** `unfoldedcircle/integration-hass:0.30.0-alpha.1` is that build, and `unfoldedcircle/integration-hass:latest` is still the last release

### Requirement: A build checks the licences and sources of its dependencies

The build SHALL fail when a dependency of the driver has a licence that is not in the list of
accepted licences, comes from another source than the package registry or a named repository of
Unfolded Circle, or is a crate the project bans, such as a second cryptographic library.

#### Scenario: Dependency under the GPL

- **WHEN** a pull request adds a dependency licensed under the GPL
- **THEN** the build fails and names the dependency and its licence

## MODIFIED Requirements

### Requirement: A release is a tag with the version of the package

A release SHALL be a git tag `vX.Y.Z`, and a pre-release a tag with `-alpha.N`, `-beta.N` or
`-rc.N` after it. The tag without `v` SHALL be the version in the manifest of the driver and follow
semantic versioning. The tagging tool of the repository SHALL refuse a version of another form,
one that differs from the manifest, and a tag that exists. It SHALL create the tag with a message
that lists the changes since the tag before, and push it only after the maintainer confirmed it.

#### Scenario: Version of the manifest

- **GIVEN** the manifest of the driver has the version 0.30.0
- **WHEN** a maintainer runs the tagging tool with `0.30.0` and confirms
- **THEN** the tag `v0.30.0` is created with the list of changes and pushed

#### Scenario: Another version than the manifest

- **GIVEN** the manifest of the driver has the version 0.30.0
- **WHEN** a maintainer runs the tagging tool with `0.31.0`
- **THEN** the tool ends with an error and creates no tag

### Requirement: The driver is built for the Remote and for Linux x86-64

Every build SHALL produce the driver for two targets: for the Remote, as a 64-bit Arm Linux
executable tuned for its `cortex-a55` processor, and for Linux on x86-64. Both SHALL be release
builds without debug symbols, resolve names with the resolver of the system, and run with version
2.34 or newer of the GNU C library. A build that needs a newer one SHALL fail.

#### Scenario: Build of a release

- **WHEN** the tag `v0.30.0` is built
- **THEN** there is one driver executable for the Remote and one for Linux x86-64

#### Scenario: Name in the local network

- **GIVEN** a system that resolves `homeassistant.local`
- **WHEN** the driver on it looks up that name
- **THEN** it gets the address the system gives

### Requirement: A driver archive holds the executable and its version

A driver archive SHALL hold, at its top level, the executable `uc-intg-hass` with its file
permissions, the configuration file `configuration.yaml` and the text file `version.txt`, also the
archive of a pre-release and of a change of the branch of the move. The metadata of the driver SHALL
be part of the executable: the archive SHALL hold no `driver.json`.

#### Scenario: Content of the archive for the Remote

- **WHEN** the archive `uc-intg-hass-v0.20.0-UCR2.tar.gz` is unpacked
- **THEN** it gives `uc-intg-hass`, `configuration.yaml` and `version.txt`, and no `driver.json`

#### Scenario: Archive of a pre-release

- **WHEN** the archive `uc-intg-hass-v0.30.0-alpha.1-UCR2.tar.gz` is unpacked
- **THEN** it gives the same files as the one of a release

### Requirement: The test tools are built for Linux and Windows

Every release SHALL hold the two command-line tools `ha-test` and `voice-command` for Linux and
Windows, in the archives `ha-test_Linux-x64.tar.gz` and `ha-test_Windows-x64.zip`. Each archive
SHALL hold both tools and `home-assistant.json`, a template of the configuration file the tools
read.

#### Scenario: Tools for Windows

- **WHEN** the archive `ha-test_Windows-x64.zip` of a release is unpacked
- **THEN** it gives `ha-test.exe`, `voice-command.exe` and `home-assistant.json`

### Requirement: A release tag publishes a release with all archives

For a tag `vX.Y.Z` the build SHALL publish a release of the repository under that tag, not
marked as a pre-release, with the two driver archives, the two archives of the test tools and
the hash file, and with release notes generated from the changes since the release before.

#### Scenario: Release 0.20.0

- **WHEN** the tag `v0.20.0` has been built
- **THEN** the release `v0.20.0` holds `uc-intg-hass-v0.20.0-UCR2.tar.gz`, `uc-intg-hass-v0.20.0-Linux-x64.tar.gz`, the two `ha-test` archives and `uc-intg-hass.hash`

### Requirement: A release publishes the container image

For a release tag the build SHALL publish the container image `unfoldedcircle/integration-hass`
for Linux on x86-64 and on 64-bit Arm, with the tags `latest` and the version `X.Y.Z` without `v`.
A build of the main branch SHALL NOT publish an image.

#### Scenario: Image of a release

- **WHEN** the tag `v0.30.0` has been built
- **THEN** `unfoldedcircle/integration-hass:0.30.0` and `unfoldedcircle/integration-hass:latest` are that release

#### Scenario: Development build

- **WHEN** a commit is merged into the main branch
- **THEN** the tag `latest` of the image stays the last release

#### Scenario: Computer with an Arm processor

- **WHEN** the image is started on a computer with a 64-bit Arm processor, such as a Raspberry Pi 4
- **THEN** the driver runs natively, without emulation

### Requirement: The image runs the Linux executable of the release as an unprivileged user

The image SHALL hold the content of the archive for Linux of the release in `/app`, on a base
with the C library of Debian 12 and the certificate authorities, and without a shell and a package
manager. A container SHALL start `/app/uc-intg-hass` with `/app` as its working directory, as the
user with the identifier 10000, not as root.

#### Scenario: Start of a container

- **WHEN** a container of the image is started without a command
- **THEN** the driver of the release runs as user 10000

### Requirement: The licences of the dependencies can be reported

The driver SHALL be licensed under the Mozilla Public License 2.0. The repository SHALL hold the
list of licences that are accepted for a dependency, and the list of the third-party software in the
driver with its licences, generated from the dependencies of the build. The build SHALL fail
when that list is out of date.

#### Scenario: New dependency

- **WHEN** a contributor adds a dependency and does not generate the list again
- **THEN** the build of the pull request fails, and with the new list it passes

### Requirement: Changed dependencies are checked for known vulnerabilities

The dependencies of the driver SHALL be checked against the advisory database of the Rust
ecosystem for each change. The check SHALL fail for a dependency with a known vulnerability. On a
pull request the failure SHALL be shown and not block it.

#### Scenario: Vulnerable dependency

- **WHEN** a change of the lock file with a dependency that has a published advisory is merged
- **THEN** the check of that commit fails and names the advisory

## RENAMED Requirements

- FROM: `### Requirement: The test tools are built for Linux, Windows and macOS`
- TO: `### Requirement: The test tools are built for Linux and Windows`
