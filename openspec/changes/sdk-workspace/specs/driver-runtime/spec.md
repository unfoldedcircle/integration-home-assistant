# Spec Delta

## ADDED Requirements

### Requirement: The option for a configuration file is accepted and ignored

The driver SHALL accept the option `-c` or `--config` with a file name, which the driver before the
move read its defaults from, and SHALL start without reading the file. It SHALL log a warning that
the option has no effect. A file `configuration.yaml` in the working directory SHALL NOT be read
either.

#### Scenario: Start script of an earlier version

- **WHEN** the driver is started with `-c configuration.yaml`
- **THEN** it starts and listens for Remotes, and its log holds a warning that the file is not read

## MODIFIED Requirements

### Requirement: The version answer names the driver, its version and the API model

The driver SHALL answer `get_driver_version` with the response `driver_version`: `name`, the
English name of the driver, `version.driver`, the version of the driver, and `version.api`, the
version of the Integration API the driver implements. It SHALL answer it also while it needs a
setup.

#### Scenario: Version request

- **WHEN** a Remote sends `get_driver_version` to a driver of version 0.30.0 that implements version 0.21.1 of the Integration API
- **THEN** the answer holds the name `Home Assistant`, `version.driver` `0.30.0` and `version.api` `0.21.1`
