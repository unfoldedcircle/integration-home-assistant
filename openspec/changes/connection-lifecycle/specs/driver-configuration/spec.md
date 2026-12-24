# driver-configuration Specification Delta

## ADDED Requirements

### Requirement: The driver retries without a limit whatever number is stored

The driver SHALL read the stored setting `reconnect.attempts` and SHALL NOT limit its attempts by it. A file with the number 100, which
was the default of the versions 0.2.0 to 0.5.0, SHALL have the number 0 after the next setup.

#### Scenario: Stored limit

- **GIVEN** a stored file with `reconnect.attempts` 50
- **WHEN** the driver starts and Home Assistant cannot be reached
- **THEN** the driver keeps trying to connect after 50 failed attempts, and the stored file is unchanged

## MODIFIED Requirements

### Requirement: A file of an earlier version is read

The driver SHALL read a stored file of every released version. A setting the file does not hold
SHALL have its default: `request_timeout` 6, `disconnect_in_standby` true,
`disable_cert_validation` false and `heartbeat.ping_frames` false for the settings added since
the first version with a setup, and the default of `connection-lifecycle` for every other one.

#### Scenario: File of the first version with a setup

- **GIVEN** a stored file with `url`, `token`, `connection_timeout`, `max_frame_size_kb`, `reconnect` and a `heartbeat` without `ping_frames`
- **WHEN** the driver starts
- **THEN** it uses these values, a request timeout of 6 seconds, validates certificates and does not use ping frames

### Requirement: A stored value is used as it is stored

The driver SHALL use the value of a stored setting also when the default of that setting has
changed since it was stored. Only a setup SHALL change a stored value.

#### Scenario: Default that changed later

- **GIVEN** a file stored by a version whose default maximum frame size was 5120 kilobytes, with `max_frame_size_kb` 5120
- **WHEN** a version with another default starts
- **THEN** it uses a maximum frame size of 5120 kilobytes

## REMOVED Requirements

### Requirement: 100 reconnect attempts are read as no limit

**Reason**: There is no limit any more (D-CL-8).
**Migration**: "The driver retries without a limit whatever number is stored".
