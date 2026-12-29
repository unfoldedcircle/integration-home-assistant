# Spec Delta

## MODIFIED Requirements

### Requirement: A change of the group volume keeps the balance

For `group_volume` the driver SHALL call `media_player.volume_set` for each member that is switched on, with its volume multiplied by the same factor for all; when all are at 0, with the group volume. It SHALL calculate from the levels before the first change until the
members change, or one of them reports another level than it was given. When no member has a volume, the command SHALL be answered with 400.

#### Scenario: Down

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume` with 20
- **THEN** the driver sets the volumes 20 and 10

#### Scenario: Up

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume` with 80
- **THEN** the driver sets the volumes 80 and 40

#### Scenario: Down and up again

- **GIVEN** a group with the volumes 8 and 4
- **WHEN** a Remote sends `group_volume` with 0, and then with 8
- **THEN** the volumes are 8 and 4 again

#### Scenario: Up to the end

- **GIVEN** a group with the volumes 40 and 20
- **WHEN** a Remote sends `group_volume` with 100
- **THEN** the driver sets the volumes 100 and 50

#### Scenario: All members at 0

- **GIVEN** a group with the volumes 0 and 0
- **WHEN** a Remote sends `group_volume` with 30
- **THEN** the driver sets the volume 30 for both
