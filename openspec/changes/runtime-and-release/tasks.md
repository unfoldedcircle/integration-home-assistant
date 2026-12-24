# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Test tools (`crates/ha-tools`)

- [x] 1.1 The crate with an empty `ha-test`, built on Linux and on Windows by the workflow (D4). A gap of the SDK on Windows is raised, not worked around.
- [x] 1.2 The options and the settings, for both tools (D2, D3).
- [x] 1.3 `ha-test` (D2, RR-3).
- [x] 1.4 `voice-command` (D2).
- [x] 1.5 Tests with `fake-ha`: `ha-test` that gets the states, and one with a wrong token; a voice command that is answered and one that fails; no Remote for the simulated component.
- [x] 1.6 The archives in the workflow and in a pre-release, with the hash file.
- [x] 1.7 The feature `mdns`, and the executable for the Remote without it (D6).

## 2. Documentation

- [x] 2.1 `README.md` (D5): the environment variables, the external driver, the build, the tools.
- [x] 2.2 `docker/README.md` and the port 9443 of the `Dockerfile`.
- [x] 2.3 `CONTRIBUTING.md`: tests cover what the driver decides, not the SDK.
- [x] 2.4 `CHANGELOG.md`, with the breaking changes, and the progress in `docs/sdk-migration/PLAN.md`.

## 3. Verification

- [x] 3.1 Both tools with a real server; recorded in the design. `voice-command` is left to the maintainers.
- [x] 3.2 The driver from the archive with the variables of the README: address, port, no advertisement, configuration directory.
- [x] 3.3 The token of an external driver: the updated SDK, the README, and a run of the driver with a token.

## 4. Checks by the maintainers

- [ ] 4.1 `voice-command` with a recorded command and a real server.
- [ ] 4.2 A Remote finds an external driver in the network, adds it and connects.
- [ ] 4.3 `ha-test` on Windows.
