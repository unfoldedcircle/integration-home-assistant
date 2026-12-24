# driver-configuration Specification Delta

## ADDED Requirements

### Requirement: A stored heartbeat interval of 0 keeps the heartbeat off

The driver SHALL use a stored heartbeat interval of 0 as it is, whatever the stored timeout is, and SHALL log a warning when it connects without a heartbeat.

#### Scenario: Heartbeat that is off

- **GIVEN** stored settings with a heartbeat interval of 0 and a timeout of 0
- **WHEN** the driver starts
- **THEN** it sends no heartbeat to Home Assistant

## MODIFIED Requirements

### Requirement: A setup whose settings cannot be stored fails

When the stored file cannot be written, the driver SHALL show the setup page again with that reason, and SHALL keep using the settings it had before.

#### Scenario: Configuration directory not writable

- **GIVEN** a configured driver whose configuration directory cannot be written
- **WHEN** the user enters another address in a setup
- **THEN** the page is shown again and says that the settings cannot be stored, and the driver stays connected to the address it had

### Requirement: A stored value is used as it is stored

The driver SHALL use the value of a stored setting also when the default of that setting has
changed since it was stored. A value above the highest one that `driver-setup` declares for the setting SHALL be used as that highest value, with a warning in the log. Only a setup SHALL change a stored value.

#### Scenario: Default that changed later

- **GIVEN** a file stored by a version whose default maximum frame size was 5120 kilobytes, with `max_frame_size_kb` 5120
- **WHEN** a version with another default starts
- **THEN** it uses a maximum frame size of 5120 kilobytes

#### Scenario: Value above the limit

- **GIVEN** a stored file with a `request_timeout` of 45 seconds
- **WHEN** the driver starts
- **THEN** it uses a request timeout of 30 seconds, and the stored file is unchanged

### Requirement: Reconnect and heartbeat settings out of range are replaced by the defaults

Reconnect settings with a `backoff_factor` below 1, a `duration_ms` below 100 or a
`duration_max_ms` below 1000 SHALL be replaced as a whole by the default reconnect settings.
Heartbeat settings with an interval of 1 to 4 seconds, or with an interval other than 0 and a timeout that is not
longer than it, SHALL be replaced as a whole by the default heartbeat settings. The other settings SHALL
be kept.

#### Scenario: Timeout not longer than the interval

- **GIVEN** stored settings with a heartbeat interval of 30 seconds and a timeout of 30 seconds
- **WHEN** the driver starts
- **THEN** it uses the default heartbeat interval and timeout, and the stored address and token

#### Scenario: Reconnect delay too short

- **GIVEN** stored settings with `reconnect.duration_ms` 50 and `reconnect.attempts` 3
- **WHEN** the driver starts
- **THEN** it uses the default reconnect settings, including the default number of attempts
