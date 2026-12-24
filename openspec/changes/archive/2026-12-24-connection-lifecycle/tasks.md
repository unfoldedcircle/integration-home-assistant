# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Connection (`crates/intg-hass/src/home_assistant.rs`)

- [x] 1.1 `ConnectionOptions` from the environment, the client configuration and the retry policy from the settings, with unit tests (D4, D5).
- [x] 1.2 `HomeAssistant`: the hub, the supervisor, the connect function, the client in use (D1, D2).
- [x] 1.3 The series of attempts with its address, token and numbers for the log (D3, D6).
- [x] 1.4 The dependency `log` without trace records, with a test of the level (D7).
- [x] 1.5 `main.rs` starts it.

## 2. Tests (`crates/intg-hass/tests/connection.rs`)

- [x] 2.1 When the driver connects and disconnects: a Remote connects, asks, leaves, sleeps, wakes up; two Remotes.
- [x] 2.2 Failures: unreachable, lost, dropped at once with growing delays, unreadable, too large, a refused subscription, an unanswered heartbeat.
- [x] 2.3 The token: rejected, missing, provided later, kept by a retry, read anew after a standby, also one that falls between two attempts.
- [x] 2.4 Commands: waiting for the connection, refused after 1.5 seconds and not sent later, refused while Home Assistant cannot be reached.
- [x] 2.5 The program itself (`tests/start.rs`): it connects with the stored settings, by the default file name and by `UC_USER_CFG_FILENAME`.
- [x] 2.6 With `RUST_LOG=trace`, no output has the access token (run by hand, recorded here). Done with the simulated Home Assistant: none with the feature of D7; without it, four lines have the token.

## 3. Documents

- [x] 3.1 `docs/sdk-migration/PLAN.md`: the prerequisites P15 (CL-5) and P16 (CL-1), the progress.
- [x] 3.2 `THIRD-PARTY-LICENSES.md` with the libraries of the client.
- [x] 3.3 `CHANGELOG.md`: no entry with this change, since it has no entities; the entries for the standby, the attempts and the component check come with the first version that can be used (M8).

## 4. Follow-up

- [x] 4.1 After the fixes of CL-5 and CL-7 in the SDK: tests with the command directly behind the wake-up, and with a connect request while the token is being rejected. Both fail with the SDK before the fixes.
