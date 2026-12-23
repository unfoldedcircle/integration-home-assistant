# Tasks

Phase 1 comes first. Phases 2 and 3 change different files and can run in parallel. Phase 4 needs
both. At the end of every phase these pass: `cargo fmt --all -- --check`,
`cargo clippy --locked --workspace --all-targets --features uc-intg-hass/mdns-sd,uc-intg-hass/audio -- -D warnings`,
`cargo test --locked --workspace --features uc-intg-hass/mdns-sd`.

## 1. Workspace

- [x] 1.1 Move the driver of today with `git mv` to `crates/legacy` (`src`, `tests`, `build.rs`, `resources`, `configuration.yaml`, `Cargo.toml`) and add the workspace manifest with lints and profile (design D1); verify that its 746 tests pass, that no version in `Cargo.lock` changed, and that `git log --follow` shows the history of a moved file.
- [x] 1.2 Reduce `.cargo/config.toml` to the setting for Windows (design D5); verify that `cargo build -v` for the host passes no `target-cpu`.
- [x] 1.3 Add `tools/check-headers.sh` for the header of `CONTRIBUTING.md` in every `.rs` file under `crates/`, except the moved driver in `crates/legacy`; verify it passes on the tree and fails on a file without the header.
- [x] 1.4 Update `CONTRIBUTING.md`, `AGENTS.md`, `openspec/config.yaml` and the build section of the README for the workspace: the commands above, and how `main` is merged (design D8); verify the commands run as written.

## 2. Driver crate

- [x] 2.1 Add `driver.json` at the root (design D2) and `crates/intg-hass` with the SDK at `ecdbc15d5b57c83e15bc7ec86b0a38f49ecf6a81`; verify with a unit test that the metadata has the identifier `hass`, the port 8000 and the version of the build.
- [x] 2.2 Take over the version logic of today (design D3); verify that `crates/legacy` and `crates/intg-hass`, built from the same tree, print the same version: for a clean tree, with a changed file (`-dirty`), and from a copy without git (each `<its manifest>-non-git`).
- [x] 2.3 Add the command line (design D4) and its unit tests: `--version`, `--help`, `-c` with and without a file, an unknown option.
- [x] 2.4 Add `main` (design D4); verify with a test against the SDK's `TestRemote` that `get_driver_version` gives the version of the build and the API version of the SDK, `get_driver_metadata` the metadata, and `get_available_entities` an empty list; verify by hand that the driver listens on port 8000 and ends on SIGTERM with exit code 0.

## 3. Dependency and licence checks

- [x] 3.1 Add `deny.toml` (design D7); verify that `cargo deny --locked check` passes, and that it fails in a scratch change with `ring` and in one with a dependency under the GPL.
- [x] 3.2 Replace `about.toml` and the templates, generate `THIRD-PARTY-LICENSES.md`; verify it lists `ucr-integration`, `tokio` and `aws-lc-rs` with their licences and none of the crates only `crates/legacy` uses.
- [x] 3.3 Describe in `CONTRIBUTING.md` how the list is generated and what to do with a refused licence; verify the commands run as written.

## 4. Version, packaging, workflow

- [x] 4.1 Change `tools/git-tag.py` for the manifest of the driver and for pre-releases, and add the comparison of tag and manifest to the workflow (design D3); verify in a scratch clone with a matching, a differing, a malformed and an existing version.
- [x] 4.2 Add `tools/package.sh` (design D5); verify by building in `rust:1.98.1-bookworm` and comparing the names and permissions of the files in the archive with those of `uc-intg-hass-v0.20.0-UCR2.tar.gz`: they are the same.
- [x] 4.3 Replace `docker/Dockerfile`, `docker/build.sh` and `docker/README.md` (design D5); verify that the image runs as user 10000, writes to a new volume at `/config`, has the labels, and has no shell.
- [x] 4.4 Replace `.github/workflows/build.yml` (design D5); verify with `actionlint`, and that the pull request runs every job green and offers both archives.
- [x] 4.5 Add the job for pre-releases (design D6); verify with `actionlint`, with a tag that differs from the manifest in a scratch run of the comparison, and by reading that nothing in the workflow names `latest` as a tag to publish.
- [x] 4.6 Add the `CHANGELOG.md` entry under "Unreleased": the first pre-releases of the driver on the SDK.

## 5. Checks on devices, by the maintainers

- [x] 5.1 On a Remote Two and a Remote 3 whose Home Assistant driver is set up: run the driver of the archive in place of the released one. The Remote connects and shows the version of the build, and the log has the start line. Note the memory of the process. Go back to the released driver: the setup and the entities work as before. (Done by the maintainers on a Remote 3, 2026-12-23. Left out on a Remote Two, which runs the driver in the same environment on the same processor. Memory at rest, `VmRSS`: 5.4 MB, without a connection and entities; the released driver 15.6 MB.)
- [ ] 5.2 Start the image of the pull request on x86-64 Linux, on a computer with an Apple processor and on a Raspberry Pi 4 or similar; a Remote connects to it on port 8000.

## Workflow follow-up

- Archive the change in a pull request of its own after the implementation has merged.
- The first tag, `v0.30.0-alpha.1`, when the maintainers ask for it. Check afterwards that the newest release and the image `latest` are unchanged.
