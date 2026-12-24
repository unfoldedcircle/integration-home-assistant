# driver-setup Specification Delta

## MODIFIED Requirements

### Requirement: A driver that needs a setup refuses other requests

While the driver needs a setup, it SHALL answer a request for the available entities or the entity states at once with the
code 503, as `entity-catalog` defines, and an entity command as one for an entity it does not have. It SHALL answer the
requests for the driver version, the driver metadata and the device state, and the requests of the setup, as at any other
time. While a setup of a configured driver runs, requests about entities SHALL be answered as at any other time.

#### Scenario: Entities before a setup

- **GIVEN** a driver that needs a setup
- **WHEN** a Remote asks for the available entities
- **THEN** the request is answered at once with the code 503 and the reason `DEVICE_UNAUTHORIZED`

#### Scenario: Metadata before a setup

- **GIVEN** a driver that needs a setup
- **WHEN** a Remote asks for the metadata of the driver
- **THEN** the driver answers with its metadata, including the introduction page

### Requirement: A driver that needs a setup connects once it has connection data

When a Remote connects to a driver that needs a setup, wakes up, or asks it to connect again, and an address and a token are
available by then, as `driver-configuration` defines, the driver SHALL connect, and SHALL answer the requests of a Remote as a
configured driver, without a setup. Without an address or a token it SHALL NOT connect.

#### Scenario: The Remote provides the connection data later

- **GIVEN** a driver that needs a setup, and a Remote that provides an address and a token afterwards
- **WHEN** the Remote asks the driver to connect again
- **THEN** the driver connects to that address with that token

#### Scenario: Connect request without a token

- **GIVEN** a driver that needs a setup and has no token from any source
- **WHEN** a Remote asks the driver to connect
- **THEN** the driver does not connect to Home Assistant
