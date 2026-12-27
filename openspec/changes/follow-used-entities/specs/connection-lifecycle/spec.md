# connection-lifecycle Specification Delta

## ADDED Requirements

### Requirement: The driver is connected once it is authenticated

On a new connection the driver SHALL authenticate with the access token first. The connection SHALL count as usable when Home Assistant has accepted the token: from then on the driver SHALL pass a command of
a Remote on to Home Assistant, without waiting for the answer about the Home Assistant component, for a subscription or for the states. Until then it SHALL NOT pass a request of a Remote that needs Home
Assistant on to it.

#### Scenario: Command right after the wake-up

- **GIVEN** a connection on which Home Assistant has accepted the token and has not answered the request for the component yet
- **WHEN** a Remote sends an entity command
- **THEN** the driver sends the `call_service` at once

#### Scenario: Command before the authentication

- **GIVEN** a connection on which Home Assistant has not accepted the token yet
- **WHEN** a Remote sends an entity command
- **THEN** the command is not sent to Home Assistant before `auth_ok`

#### Scenario: Subscription that is refused afterwards

- **GIVEN** a connection that is usable
- **WHEN** Home Assistant refuses the subscription to the used entities
- **THEN** the driver closes the connection, and connects again as after every lost connection

## REMOVED Requirements

### Requirement: The driver is connected once it is authenticated and gets entity changes

**Reason**: A command needs neither the Home Assistant component nor a subscription. Waiting for their answers delayed the first command after a wake-up, and without a used entity there is no subscription to wait for.
**Migration**: "The driver is connected once it is authenticated". The states still wait until they are read, as `entity-catalog` defines.
