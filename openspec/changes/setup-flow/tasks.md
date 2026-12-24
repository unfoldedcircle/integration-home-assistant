# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Texts

- [x] 1.1 The catalogs in 15 languages, the list from the build script, and the test for the keys and parameters (D6).
- [x] 1.2 The other languages in `driver.json`.
- [x] 1.3 The language of the setup and English are sent (D6, SF-8), which the SDK does.

## 2. Flow (`crates/intg-hass/src/setup/`)

- [x] 2.1 The address: the form of today with its unit tests; the pages with their fields, the limits and the rules for two fields (D4, D5).
- [x] 2.2 The settings: stored values above the limits are capped, and a heartbeat interval of 0 stays (D5).
- [x] 2.3 The check with its limit and its texts (D2).
- [x] 2.4 The flow: order of the pages, errors, saving without a connection, storing, the end (D1).
- [x] 2.5 The time limit of 300 seconds; after the SDK can do it, an invalid `UC_SETUP_TIMEOUT` as an error in the log (SF-6).

## 3. Connection (`crates/intg-hass/src/home_assistant.rs`)

- [x] 3.1 The SDK at `dc29673` or later.
- [x] 3.2 New settings and reconnect delays while the driver runs, and waiting for the connection made with them (D3).

## 4. Verification

- [x] 4.1 Tests of the pages with the simulated Remote, and unit tests of their input: first setup, reconfiguration, expert, connection data of the Remote, every error and every limit, saving without a connection.
- [x] 4.2 Tests with the simulated Remote and `fake-ha`: a wrong token, no server, no WebSocket server, a certificate that is not trusted, an abort during the check, new settings while connected. What the SDK does by itself (time limit, second Remote, language) is tested there.
- [x] 4.3 No text and no log has the token.
- [x] 4.4 Compare the pages with those of the released driver in English, German and French; recorded in the design.
- [x] 4.5 `CHANGELOG.md`: the entries for M4 to M8 that a user notices, with those that `settings-store` left for this change. Progress in `docs/sdk-migration/PLAN.md`, and D1 in its row of M8.

## 5. Device checks (maintainers, with a Remote)

- [ ] 5.1 A first setup and a reconfiguration, on the Remote and in the web configurator, with a wrong token first.
- [ ] 5.2 A setup with the connection data of the Home Assistant component.
- [ ] 5.3 The expert page with a value out of range, and a server with its own certificate.
- [ ] 5.4 A setup while Home Assistant is off, saved without a connection, then Home Assistant is started.
- [ ] 5.5 The update from the released driver: no new setup, same entities.
