# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Connection (`crates/intg-hass/src/home_assistant.rs`)

- [ ] 1.1 `ConnectionOptions` from the environment, the client configuration and the retry policy from the settings, with unit tests (D4, D5).
- [ ] 1.2 `HomeAssistant`: the hub, the supervisor, the connect function, the client in use (D1, D2).
- [ ] 1.3 The series of attempts with its address, token and numbers for the log (D3, D6).
- [ ] 1.4 The dependency `log` without trace records, with a test of the level (D7).
- [ ] 1.5 `main.rs` starts it.

## 2. Tests (`crates/intg-hass/tests/connection.rs`)

- [ ] 2.1 When the driver connects and disconnects: a Remote connects, asks, leaves, sleeps, wakes up; two Remotes.
- [ ] 2.2 Failures: unreachable, lost, dropped at once with growing delays, unreadable, too large, a refused subscription, an unanswered heartbeat.
- [ ] 2.3 The token: rejected, missing, provided later, kept by a retry, read anew after a standby, also one that falls between two attempts.
- [ ] 2.4 Commands: waiting for the connection, refused after 1.5 seconds and not sent later, refused while Home Assistant cannot be reached.
- [ ] 2.5 The program itself (`tests/start.rs`): it connects with the stored settings, by the default file name and by `UC_USER_CFG_FILENAME`.
- [ ] 2.6 With `RUST_LOG=trace`, no output has the access token (run by hand, recorded here).

## 3. Documents

- [ ] 3.1 `docs/sdk-migration/PLAN.md`: the prerequisites P15 (CL-5) and P16 (CL-1), the progress.
- [ ] 3.2 `CHANGELOG.md`: no entry with this change, since it has no entities; the entries for the standby, the attempts and the component check come with the first version that can be used (M8).

## 4. Follow-up

- [ ] 4.1 After the fix of CL-5 in the SDK: a test with the command directly behind the wake-up.
