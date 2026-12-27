# media-player-entity Specification Delta

## MODIFIED Requirements

### Requirement: The clock difference is learned from the events of Home Assistant

For each state change of Home Assistant that carries the time at which it was fired, of any entity the driver follows, the
driver SHALL note the time of its arrival minus that time. `home-assistant-connection` defines which changes carry it. The clock difference SHALL be the
smallest of the values of the last 32 such changes: a change arrives right after it was fired, so
the smallest value is the nearest to the true difference.

#### Scenario: Event that arrived late

- **GIVEN** three changes that arrived 5 seconds, 20 milliseconds and 3 seconds after they were fired
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:30:00+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:30:00.020Z`

#### Scenario: Clock of the server that was set

- **GIVEN** one change that arrived at the time it was fired, and after it 32 changes that arrived 10 seconds after theirs
- **WHEN** Home Assistant gives `media_position_updated_at` `2026-12-15T07:40:05+00:00`
- **THEN** the media player has `media_position_updated_at` `2026-12-15T07:40:15.000Z`

#### Scenario: States of a new subscription

- **GIVEN** a media player that was paused an hour ago
- **WHEN** the driver connects and gets its state with the first event of the subscription
- **THEN** the clock difference is not learned from it
