# entity-catalog Specification Delta

## MODIFIED Requirements

### Requirement: Without a connection to Home Assistant, entity requests are answered as unavailable

While the driver has loaded no entities since its start, it SHALL answer a request for the available entities or the
entity states with the code 503 and a code that names the reason, and SHALL NOT answer with an empty list. While it
connects or loads the entities, the answer SHALL wait for them, at most 5 seconds.

#### Scenario: Home Assistant cannot be reached

- **GIVEN** a configured driver that was just started and whose Home Assistant server refuses connections
- **WHEN** a Remote asks for the available entities after an attempt has failed
- **THEN** the answer has the code 503 and the reason `DEVICE_UNREACHABLE`

#### Scenario: Rejected token

- **GIVEN** a driver that was just started and whose token Home Assistant has rejected
- **WHEN** a Remote asks for the available entities
- **THEN** the answer has the code 503 and the reason `DEVICE_UNAUTHORIZED`

#### Scenario: Home Assistant is slow

- **GIVEN** a configured driver that was just started and whose Home Assistant server accepts the connection and does not answer
- **WHEN** a Remote asks for the available entities
- **THEN** the answer comes after 5 seconds, with the code 503 and the reason `ENTITIES_LOADING`

#### Scenario: Home Assistant has no entities

- **GIVEN** a Home Assistant server without an entity the driver offers
- **WHEN** a Remote asks for the available entities, and the driver has read them
- **THEN** the answer is an empty list
