# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Entity

- [x] 1.1 Read the pipelines with the display information, and keep the ones read last (D1).
- [x] 1.2 The entity with its name from the catalogs, its profiles, features and audio format; names the SDK refuses (VA-5).
- [x] 1.3 The entity in every list of the catalog, and its removal when the last pipeline is gone.

## 2. Session (`crates/intg-hass/src/voice/`)

- [x] 2.1 The events of a run as reports, errors and its end, without I/O.
- [x] 2.2 The table of the runs, and the events of the connection for it (D3).
- [x] 2.3 The handler: waiting for a connection, the run, the audio, the reports, the end (D2, D4, D5).
- [x] 2.4 A session that is given up (D4).

## 3. Verification

- [x] 3.1 Unit tests of the entity and of every event and error code of the living spec.
- [x] 3.2 Tests with the simulated Remote and `fake-ha`: a whole session with and without a spoken answer, each kind of failure, a refused run, a Remote that is gone while the user speaks and after that, a lost connection, a command with the wake-up. What the SDK does by itself (one session at a time, the time limit, the audio format, unknown commands) is tested there.
- [x] 3.3 The entity of both drivers side by side with a real server, read only; recorded in the design.
- [x] 3.4 `CHANGELOG.md` and the progress in `docs/sdk-migration/PLAN.md`.

## 4. Device checks (maintainers, with a Remote)

- [ ] 4.1 A voice command with a text answer and one with a spoken answer, with the preferred and another profile.
- [ ] 4.2 A voice command that wakes the Remote.
- [ ] 4.3 What the Remote shows when nothing was understood, when the profile is gone, and when Home Assistant is off (D-VA-6).
