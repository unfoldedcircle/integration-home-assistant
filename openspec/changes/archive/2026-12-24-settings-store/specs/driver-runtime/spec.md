# driver-runtime Specification Delta

## ADDED Requirements

### Requirement: The address and the token of Home Assistant can come from the environment

The driver SHALL take the address of Home Assistant from `UC_HASS_URL` and the access token from
`UC_HASS_TOKEN`, before the stored settings, as `driver-configuration` defines. An empty variable
SHALL count as an empty value. No other setting for the connection to Home Assistant SHALL be taken from a
variable that starts with `UC_HASS_` and the name of that setting. When `UC_HASS_URL` is no URL with
the scheme `ws`, `wss`, `http` or `https`, the driver SHALL end with an error.

#### Scenario: Container without a setup

- **WHEN** the driver is started with `UC_HASS_URL=http://ha.example.com:8123/api/websocket` and `UC_HASS_TOKEN` with a token
- **THEN** it uses `ws://ha.example.com:8123/api/websocket` and that token, whatever the stored settings say

#### Scenario: Reconnect attempts from the environment

- **WHEN** the driver is started with `UC_HASS_RECONNECT_ATTEMPTS=5`
- **THEN** the variable has no effect

#### Scenario: Address that cannot be used

- **WHEN** the driver is started with `UC_HASS_URL=ha.example.com`
- **THEN** it ends with an error that names the variable, and does not listen

## REMOVED Requirements

### Requirement: A setting of a path without an underscore follows the environment

**Reason**: The rule came with a library the driver does not use any more, and worked for a few settings only
(disposition D-DR-7).
**Migration**: `UC_HASS_URL` and `UC_HASS_TOKEN` are defined by a requirement of their own. The variables of the
listeners stay defined by "Address and ports follow the environment". `UC_HASS_RECONNECT_ATTEMPTS` has no
replacement: the limit of attempts goes (D-CL-8).
