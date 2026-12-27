# Home Assistant integration: plan of the move to the Rust integration SDK

| | |
|---|---|
| **Status** | Accepted 2026-12-23 |
| **Decision** | [ADR 0002](../adr/0002-move-the-driver-to-the-rust-integration-sdk.md) |
| **Baseline** | Driver 0.20.0 with the fixes on `main` up to `aac289a`; living specs in [openspec/specs/](../../openspec/specs/) (19 capabilities, 350 requirements) |
| **Target** | `ucr-integration` ([integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk), `747d288`; the spikes used `672ca83`), Tokio, no Actix |
| **Model** | The Rust rewrite of [integration-androidtv](https://github.com/unfoldedcircle/integration-androidtv/tree/rust) |

This file is the method of the move: stages, order, gates and decisions. It is not an
OpenSpec artifact. The work itself is tracked in `openspec/changes/*`; this file stays the
roadmap and records the progress.

## 1. Summary

The driver has two sides. Towards the Remote it implements the Integration API itself
(`src/server`, `src/controller`, about 3,300 lines on Actix): the SDK replaces this. Towards
Home Assistant it is a WebSocket client with the conversion of entities and commands
(`src/client`, about 12,900 lines): this stays, moves to Tokio, and becomes a crate of its own.

Three things make the move more than swapping the server:

1. **The SDK does not fit the entity model yet.** The entities of this driver are those of a Home
   Assistant server: possibly thousands, read from Home Assistant when a Remote asks, changing
   at any time. The SDK expects a driver to register its entities. With the Unfolded Circle
   component for Home Assistant, the driver also needs the name of a Remote and the entities it
   subscribed to, which the SDK does not give a driver. The move depends on changes in the SDK
   (section 5).
2. **The best tested code is rewritten.** The conversion of entities and commands has about 700
   unit tests on the wire form of the Integration API. On the SDK it produces typed entities and
   updates. The tests are the reference and are carried over.
3. **Existing installations must keep working**: entity identifiers, the stored settings, the
   driver identifier, the connection data a Remote provides.

The plan therefore starts with what does not depend on the SDK (workspace, simulated Home
Assistant, client on Tokio, settings), while the entity model is settled by a spike and the
SDK changes are made, and joins both in the middle.

## 2. Rules

- **The living specs are the contract.** A migration change reproduces a baseline requirement or
  carries a delta. The dispositions of the baseline
  ([dispositions.md](../../openspec/changes/archive/2026-12-23-baseline-driver/dispositions.md))
  say what was decided: `Fix` and `Drop` items are deltas of the change named in section 6.
- **No workarounds.** Where the SDK does not fit, the answer is an SDK issue or change, or a
  decision of the maintainers, recorded in the design of the change.
- **`main` stays releasable.** Patch releases are made from `main`. `main` is merged into
  `sdk-migration` regularly. The branch is rebased only until the implementation of M1 starts;
  after that there is no rebase and no force push. A fix on
  `main` in code that the move rewrites is made again on the branch and noted in section 11.
- **Idiomatic Tokio**: one task owns a connection and its state; `mpsc` inbox with `oneshot`
  replies, `watch` for state, `CancellationToken` and `JoinSet` for lifetime; futures stay
  `Send`. No actor framework, no `Arc<Mutex<…>>` sprawl, no globals.
- **Bounded and quiet on the Remote**: every queue, buffer, retry and timeout has a bound stated
  in the design; no busy polling.
- **Every dependency is a decision**: named with its license in the proposal, default features
  off, one crypto provider (`aws-lc-rs`), checked by `cargo deny`.
- **One change, one plan, then code.** Each change is an OpenSpec change. Its artifacts are
  reviewed in a pull request of their own before the implementation starts. A change is archived
  after its implementation has merged, in a pull request of its own.

## 3. Target

```
crates/
  ha-client/      Home Assistant WebSocket client: connection, protocol, the messages of the
                  Home Assistant component. Tokio; no dependency on the SDK.
  fake-ha/        Simulated Home Assistant for tests, with and without the component.
  intg-hass/      The driver on the SDK: settings, connection lifecycle, entities, setup, voice.
  ha-tools/       The command-line tools ha-test and voice-command.
  legacy/         The driver of today, unchanged, as the reference. Removed at the cutover.
openspec/  docs/adr/  docs/sdk-migration/  driver.json  tools/
```

| Area | Direction |
|---|---|
| Runtime | Tokio multi-thread; no Actix in the released driver |
| Integration API | `ucr-integration`, pinned by `rev`; `uc_api` at the tag the SDK uses |
| Home Assistant connection | Own crate `ha-client`: a protocol core without I/O and a thin Tokio layer; WebSocket transport by the Tokio client of `ucr-ws-client` |
| Entities | Typed entities of the SDK; identifier = the Home Assistant entity identifier, unchanged |
| Settings | `home-assistant.json` read as it is; written as a whole file; no YAML file; the named environment variables |
| Setup | An own setup flow of the SDK with the checkbox `expert`; texts from catalogs in every language of the Remote |
| Logging | `tracing` through the SDK; `RUST_LOG` stays |
| Build | glibc executables built in Debian 12, without the Buildroot toolchain: for the Remote (aarch64) and for Linux x86-64; the container image stays, for x86-64 and arm64, without a shell (ADR 0004) |
| Version | From `git describe`, as today; the build of a tag fails when it differs from the manifest |
| Checks | `cargo fmt`, `cargo clippy --all-targets`, `cargo test`, `cargo deny`, header check, OpenSpec validation |

## 4. Stages

```
Stage 0  This plan and ADR 0002 on main; the branch sdk-migration
Stage 1  SDK prerequisites (issues, then changes in the SDK)        ─┐
Stage 2  Spikes: entity model, build                                 ├─ parallel
Stage 3a Migration changes that need no SDK change: M1 … M4          ─┘
   ── Gate G1: spike ADRs accepted, SDK prerequisites P1 to P5 available ──
Stage 3b Migration changes on the SDK: M5 … M10
   ── Gate G2: parity, upgrade, device checks ──
Stage 4  Cutover and release (M11)
```

## 5. Prerequisites outside this repository

Each becomes an issue with the concrete case of this driver. Who fixes it where is decided by
the maintainers. P10, commands of a device that do not wait for each other, was withdrawn: a
command stays answered once it is sent (ADR 0003).

| # | Needed | The case in this driver | Baseline | Needed by |
|---|---|---|---|---|
| P1 to P5 | Support for hubs, one request. **Done** ([#230](https://github.com/unfoldedcircle/integration-rust-sdk/issues/230)): a device that is wanted while a Remote is awake, also without entities; a refresh by the driver before the available entities and the entity states are answered, at most 5 seconds; the whole list of entities in one step; a code for the reason when there are none; a view of the connected Remotes with host name, language, awake and subscribed entities | The entities are known only after connecting, and the states of before a standby are old. The host name is the `client_id` of every message to the Home Assistant component, the subscribed entities go to it with `unfoldedcircle/event/entities/subscribe` and `unfoldedcircle/entities/states`; the language is for the text values of sensors | `home-assistant-connection`, `entity-catalog`, D-EC-5, D-EC-15, D-CL-4, D-SE-8 | M5, M6, M7b |
| P6 | The `timeout` of a voice command, for the driver. **Done**: `VoiceSession::timeout()` ([#222](https://github.com/unfoldedcircle/integration-rust-sdk/issues/222)) | Forwarded to the Assist pipeline of Home Assistant | D-VA-7 | M9 |
| P7 | The same `uc_api` tag in the SDK and in the driver. **Done**: v0.27.1 in both ([#221](https://github.com/unfoldedcircle/integration-rust-sdk/issues/221)) | The SDK had v0.27.0 | — | M1 |
| P8 | A tagged release of `ucr-ws-client` with its Tokio client. **Done**: v0.4.0 | The driver pins v0.3.0, the Actix client | — | M3 (pinned by the tag `v0.4.0`) |
| P9 | A released SDK | Gate of the final release | ADR 0002 item 7 | M11 |
| P11 | Typed entities: the tilt position of a cover, and a way to withdraw an attribute. **Done**; what stays different is in section 5.1 ([#223](https://github.com/unfoldedcircle/integration-rust-sdk/issues/223)) | A living requirement of the cover; attributes Home Assistant no longer gives, such as the brightness of a light that is off | `cover-entity`, `light-entity`, `climate-entity`, `select-entity`, `media-player-entity` | M7a, M7d |
| P12 | `TCP_NODELAY` on the connections of Remotes. **Done** ([#224](https://github.com/unfoldedcircle/integration-rust-sdk/issues/224)) | Several messages sent in one step arrived 40 ms late in spike S1 | — | — |
| P14 | A driver that was suspended before it has read `enter_standby` makes a new connection after the wake-up. **Done** ([#229](https://github.com/unfoldedcircle/integration-rust-sdk/issues/229)) | It could keep the dead connection, and the command of the button that woke the Remote went to it | D-CL-9 | M5 |
| P15 | A command that a driver reads together with the wake-up waits for the connection. **Done** ([#234](https://github.com/unfoldedcircle/integration-rust-sdk/issues/234)) | The driver was suspended in standby, and the button that wakes the Remote is the command: it is refused, as today | D-CL-9 | M11 |
| P16 | A retry policy that can be changed while the supervisor runs. **Done** ([#233](https://github.com/unfoldedcircle/integration-rust-sdk/issues/233)) | New reconnect delays of a setup | D-CL-7 | M8 |
| P17 | A list for some entities of a hub that makes it loaded, and a refresh for a request for the available entities that waited for it. **Done**: `EntityList::replace` ([#253](https://github.com/unfoldedcircle/integration-rust-sdk/issues/253)) | Without the component, only the used entities are read after a connect | `entity-catalog` | `follow-used-entities` |

Not prerequisites, because the SDK has them: a token for an external driver
(`IntegrationBuilder::auth_token`, read by the driver from an environment variable, D-DR-11);
media identifiers up to 2048 characters (D-MB-11).

### 5.1 Where the typed entities stay different from the driver of today

Decided by the maintainers in [#223](https://github.com/unfoldedcircle/integration-rust-sdk/issues/223),
which has the reasons: the SDK does not change here. Each row becomes a delta of the change named.

| Entity | With the SDK | Driver of today | Change |
|---|---|---|---|
| All | An unknown command is answered with 501 | 400 | M7a to M7d |
| All | The entity states, and the changes after a standby, hold the last value of an attribute that Home Assistant no longer gives. Any other change leaves it out, as today; `null` was agreed first, see question EB-1 | The attribute is left out of both | M7a, M7d |
| Button | Lists the feature `press` | Lists no feature; the Integration API says that every button has it | M6 |
| Climate | The limits of the temperature only as a pair, a step of at least 0.1 | Each on its own, any step. Home Assistant always gives both limits | M7a |
| Select | `cycle` is sent as `true` when the command has none | Not sent; `true` is the default of Home Assistant | M7a |
| Climate, sensor, number | A whole number is written `21.0` | `21`, the same JSON number. The display is checked on a Remote | M7a, M7b |
| Remote | `num_repeats` 1 and `hold_secs` 0 are never sent; they are the defaults of Home Assistant | Sent if the command has them, which has the same effect | M7c |
| Remote | `repeat` 0 is sent as 1; `repeat` is at most 100, `delay` and `hold` at most 10 seconds | Sent unchanged | M7c |
| Remote | A sequence without entries is refused | Sent as an empty list | M7c |
| Media player | Position and duration in whole seconds | With their fraction | M7d |
| Media player | `play_media` reads the parameter `action` only | Also `play_media_action`, its former name | M7d |
| Media player | Changed features are told at once | With the next request for the available entities | M7d |
| Media player | A text that Home Assistant gives as a number is a text, with a warning in the log | The number | M7d |
| Media player | A position without a time gets the time the driver got it | The time is `null` | M7d |
| Media browsing | A browsed item without a title gets its identifier; a child with an empty title is left out; an empty type is left out | All three are given as empty texts | M7d |
| Voice assistant | The name of a profile has 1 to 50 characters; the driver shortens a longer one | The name of the pipeline, unchanged | M9 |

## 6. Spikes

The result of a spike is an ADR and, where the SDK falls short, an issue. Spike code is
throwaway on a scratch branch.

| Spike | Question | Result |
|---|---|---|
| **S1 entity model** | Mirror every Home Assistant entity into the SDK's registry, or does the SDK ask the driver? Measured with 500, 2,000 and 5,000 entities from the simulated Home Assistant: memory, time until a Remote has its list, messages sent to a Remote, cost of a state change. One device for all entities or none (command order, availability). Typed entities against raw ones, tried with the light. How P1 to P5 would be used | ADR 0003 (entity model on the SDK); the final wording of P1 to P5 |
| **S2 build** | A static musl executable for aarch64 and x86-64 with `aws-lc-rs`: build on hosted runners, size, memory at rest against the driver of today; the container image from it | ADR 0004 (release build and image); D-PK-1, D-PK-4 |

## 7. Migration changes

Each is one OpenSpec change: a plan pull request (proposal, spec deltas, design, ADR review,
tasks), then one to three implementation pull requests into `sdk-migration`.

| Change | Content | Spec impact | Needs |
|---|---|---|---|
| **M1** `sdk-workspace` | The workspace of section 3; the driver of today moved to `crates/legacy` unchanged; lints, release profile, toolchain, `tracing`; a skeleton `intg-hass` on the pinned SDK that answers the version and metadata requests from the embedded `driver.json`; CI (fmt, clippy, test, deny, headers, OpenSpec); the version logic of today with a check of tag against manifest; packaging and the container image per ADR 0004 with the archives of today | `packaging-release` MODIFIED (D-PK-1, D-PK-4, D-PK-6, D-PK-7; of D-PK-5 the macOS archive), `driver-runtime` MODIFIED (D-DR-1 the option `-c`, D-DR-3) | S2, P7 |
| **M2** `ha-simulation` | `fake-ha`: the fake server of `tests/ha_connection.rs` as a crate, extended to states, events, services, the component's messages, media browsing and an Assist pipeline, scripted and with recorded activity; a test runs the driver of today against it | none (test tooling) | M1 |
| **M3** `ha-client` | `ha-client` on Tokio: a protocol core without I/O (authentication, identifiers, requests, subscriptions, component detection, heartbeat, with injected time; one connection for a client, the SDK reconnects) and a Tokio layer on `ucr-ws-client`; a typed API with events on a channel; the connection tests ported; a better check for the component | `home-assistant-connection` MODIFIED (D-HA-3), ADR 0005 (client crate with a core without I/O) | M2, P8 |
| **M4** `settings-store` | The stored settings read as they are without the `config` crate; written as a whole file; the token files; `disconnect_in_standby` read and ignored; the named environment variables; fixtures of every stored format | `driver-configuration` MODIFIED (D-CL-5, D-DC-4, D-DC-9, D-DR-1, D-DR-7) | M1 |
| **M5** `connection-lifecycle` | The Home Assistant connection in the driver on the SDK: when it connects and disconnects, the retry policy from the settings, disconnected in standby, a rejected token, availability instead of the device state, a command held while connecting | `connection-lifecycle` MODIFIED (D-CL-1 to D-CL-9, D-EC-16, D-DS-11), ADR 0006 (lifecycle on the SDK) | M3, M4, S1, P1 to P5, P14 |
| **M6** `entity-catalog` | The entities of Home Assistant in the SDK per ADR 0003: offered, changed, removed; the path with the component; names; switch and button as the first entity types | `entity-catalog` MODIFIED (D-EC-5 to D-EC-12), `switch-entity`, `button-entity` | M5, P1 to P5 |
| **M7a** `entities-basic` | Light, cover, climate, select as typed entities: features, attributes, commands; the unit tests carried over | the four capabilities MODIFIED where a disposition says so (D-LT-6, D-CM-3, D-CM-6 …) | M6 |
| **M7b** `entities-values` | Sensor and number: device classes, values, precision, translations, the kept number state | `sensor-entity`, `number-entity` MODIFIED (D-NU-1, D-SE-8) | M6, P1 to P5 |
| **M7c** `remote-entity` | The remote entity and its commands | `remote-entity` MODIFIED (D-RM-6) | M6 |
| **M7d** `media-player` | The media player with its attributes and commands, the media position time, browsing and searching through the SDK's media browser | `media-player-entity`, `media-browsing` MODIFIED (D-MP-5, D-MP-13, D-MB-3, D-MB-4, D-MB-7, D-MB-13) | M6 |
| **M8** `setup-flow` | The setup as a flow of the SDK: the checkbox `expert`, the address page, the expert settings after it without `disconnect_in_standby`, then the check of the connection, input shown again with its error, one set of limits, the page for connection data of the Remote, texts from catalogs in every language of the Remote | `driver-setup` MODIFIED (D-CL-5, D-DS-2 to D-DS-10) | M4, M5 |
| **M9** `voice-assist` | The voice assistant entity with profiles, a voice session of the SDK with the Assist pipeline, events and errors, the end of a session when a connection ends | `voice-assist` MODIFIED (D-VA-3, D-VA-6, D-VA-12 to D-VA-14, D-VA-16) | M6, P6 |
| **M10** `runtime-and-release` | Environment and token of an external driver, advertisement, tracing, the tools as a crate and in the releases, README and documentation | `driver-runtime`, `packaging-release` MODIFIED (D-DR-5, D-DR-8, D-DR-11 to D-DR-19, D-PK-5) | M7, M8, M9 |
| **M11** `cutover` | Gate G2; `crates/legacy` and Actix removed; a maintenance branch off `main`; `sdk-migration` merged into `main`; release | `packaging-release` MODIFIED | all, P9 |

Order: M1 first. M2, then M3; M4 next to them. S1 and the SDK prerequisites run meanwhile.
After gate G1: M5, M6, then M7a to M7d, M8 and M9 in parallel, then M10 and M11.

Speaker groups (#142, D-MP-1) use the support of the SDK and are a change of their own during or
after the move, [`speaker-groups`](../../openspec/changes/archive/2026-12-27-speaker-groups/proposal.md); they are not a
gate. [`follow-used-entities`](../../openspec/changes/follow-used-entities/proposal.md) is a change of its own as well:
without the component, the driver follows only the entities the Remotes use.

## 8. Verification

| Level | What |
|---|---|
| Unit | The conversions with the test vectors of today; the protocol core of the client without I/O and with injected time; settings with fixtures |
| Client | `ha-client` against `fake-ha`: every connection test of today, the component path, failures |
| Driver | `intg-hass` in process with the SDK's `TestRemote` on one side and `fake-ha` on the other; `SetupScript` for the setup; paused Tokio time for delays |
| Parity | The same scripted scenarios against `crates/legacy` and `intg-hass`, both on `fake-ha`; the messages a Remote gets are compared, and every difference is a delta of a change or a defect |
| Upgrade | Stored settings of every released format, and the token files, load with the same result |
| Server | The driver against a real Home Assistant with a scripted Remote, as done for the fixes of the baseline |
| Device | A checklist per change, run by the maintainers with a Remote and recorded in the change. Checks that are still open when a change is archived move to [DEVICE-CHECKS.md](DEVICE-CHECKS.md) |

**Gate G2**, all required for the final release:

- Every baseline requirement is covered by a test or a signed-off device check; every difference
  is a delta in an archived change.
- Every check in [DEVICE-CHECKS.md](DEVICE-CHECKS.md) has the result `ok`, or a decision of the maintainers.
- An installation of the released driver upgrades in place: same entities, no new setup, also
  with connection data provided by the Remote.
- The parity scenarios pass; the differences left are the decided ones. Those to be confirmed on a
  Remote are in [DIFFERENCES.md](DIFFERENCES.md), each with its result.
- Standby and wake-up, and a reconnect over several days, on a Remote. This includes how often the
  first attempt to connect after a wake-up fails, which settles the open question of ADR 0003
  (item 8).
- Size and memory at rest are not worse than the driver of today, apart from about 3 kB for each
  offered entity (ADR 0003). Measured on a Remote 3 on 2026-12-23 (`VmRSS`): 15.6 MB for the driver of
  today, 5.4 MB for the one of M1, which has no connection and no entities.
- A Remote copes with an installation of several thousand entities: the list of available entities
  and the events when they are registered.
- The SDK is a released version (P9).

## 9. Decisions

Taken (maintainers, 2026-12-23; the dispositions of the baseline have the details):

| Decision | Where |
|---|---|
| The protocol of the Home Assistant component is kept exactly | `home-assistant-connection` |
| The device state, who gets a change, changes after standby, strict input: the SDK's behaviour | D-CL-1, D-EC-11, D-EC-12, D-LT-6 |
| The container image stays; a workspace; `cargo deny`; the version as today, with a check of the tag (2026-12-23, instead of the version from the manifest in D-PK-7); one archive for the Remote with the name and content of today, and pre-releases as `hass` (2026-12-23, instead of D-PK-2 and D-PK-8) | D-PK-1 to D-PK-8 |
| glibc instead of the static musl executable first decided in D-PK-1 and D-PK-4, since musl does not resolve `homeassistant.local`; a container image without a shell, also for arm64; container images of pre-releases, never as `latest` | ADR 0004 |
| No read-only YAML file; no general `UC_` rule; no secure listener; no system mDNS library; authentication of the SDK | D-DR-1, 7, 8, 11, 15 |
| The setup checks the connection, shows errors on the page, texts from catalogs; the checkbox stays `expert` | D-DS-2 to D-DS-7 |
| Reconnect delays stay settings; the attempt limit goes | D-CL-7, 8 |
| Speaker groups with the SDK's support, not in the driver of today | D-MP-1 |
| 3 kB of memory for each offered entity; a command is answered once it is sent, as today | ADR 0003 |
| The registry of the SDK is the only list of entities. A request for them waits up to 5 seconds for current ones; 503 with a code for the reason as long as none were ever loaded | ADR 0003, D-EC-5, D-EC-16 |
| `disconnect_in_standby` goes, which changes D-CL-5: the driver always disconnects when no Remote is awake; a stored value is ignored | ADR 0003 |
| `UC_INTEGRATION_INTERFACE` takes an IP address only, which changes D-DR-6: with a host name the driver ends with an error | The requirement changes with M10 |
| The differences of the typed entities | Section 5.1 |

Questions of this plan, decided with it:

| # | Question | Decision | Used by |
|---|---|---|---|
| Q1 | Identifier and name of pre-releases | Changed on 2026-12-23 (WS-4): `hass`, "Home Assistant", as the released driver, in one archive compatible with the one of today. A pre-release takes the place of the released driver and uses its configuration directory. The released driver can read the files after a pre-release has changed them (M4). An archive for the installation as a custom integration can be added during or at the end of the move | M1 |
| Q2 | Version line | `0.30.0-alpha.N`, `-beta.N`, `-rc.N`, `0.30.0`; `0.20.x` and `0.2x` stay for `main` | M1 |
| Q3 | Typed entities of the SDK for every entity type, or raw ones for some | Typed everywhere: it gives the SDK's strict input (D-LT-6), and this driver is the SDK's acceptance test. S1 tries both with the light and confirms it in ADR 0003 | S1 |
| Q4 | The driver of today as `crates/legacy` until the cutover | Yes (ADR 0002 item 5) | M1 |
| Q5 | Who files and fixes P1 to P7 | Issues drafted from this plan; fixed in the SDK repository | Stage 1 |

## 10. Risks

| Risk | Mitigation |
|---|---|
| The SDK changes for the entity model take long | M1 to M4 and S1 do not depend on them; G1 names exactly P1 to P5 |
| Thousands of entities are too much for the registry of the SDK | S1 measured it: 3 kB each, no problem up to 5,000; G2 checks a Remote |
| The glibc of the build is newer than the one of a Remote | The build image stays at Debian 12 (glibc 2.34 needed); M1 starts the executable on a Remote |
| A fix on `main` is lost in the rewritten code | `crates/legacy` takes the merge; section 11 lists the fixes to make again; the parity scenarios run against both |
| A rewritten conversion differs from today | The unit tests are carried over with their vectors; parity scenarios on `fake-ha` |
| Behaviour that only a Remote or a real Home Assistant shows | A run against a real Home Assistant per change; device checks by the maintainers |
| The component path is only tested late | The component is simulated in `fake-ha`; a pre-release runs as `hass` (Q1), so it can be tested on a Remote |
| Voice has no tests today | M2 simulates an Assist pipeline; M9 brings the first tests |

## 11. Progress

| Stage | State |
|---|---|
| 0 Plan and ADR 0002 | Done 2026-12-23; the branch `sdk-migration` exists |
| 1 SDK prerequisites | P6, P7, P11 and P12 done 2026-12-23 (SDK `8dd17cb`); P14 done 2026-12-23 (`3c1f9ac`); P1 to P5 done 2026-12-23 (`ecdbc15`, [#230](https://github.com/unfoldedcircle/integration-rust-sdk/issues/230)); P15 and P16 done 2026-12-24 (`dc29673`); P17 done 2026-12-27 (`e04c7f8`) |
| 2 Spikes | Done 2026-12-23; ADR 0003 (S1) and ADR 0004 (S2) accepted |
| 3 Migration changes | M1 `sdk-workspace` merged (#181), open: the image on other computers (task 5.2). M2 `ha-simulation` merged (#186) and archived. M3 `ha-client` merged (#189) and archived. M4 `settings-store` merged (#192, #207) and archived. M5 `connection-lifecycle` merged (#194, #212) and archived. M6 `entity-catalog` merged (#196) and archived, open: device checks. M7a `entities-basic` implemented. M7b `entities-values` merged (#200) and archived, open: device checks. M7c `remote-entity` implemented. M7d `media-player` implemented. M8 `setup-flow` implemented. M9 `voice-assist` merged (#216). M10 `runtime-and-release` implemented. `speaker-groups` merged (#226) and archived, open: device checks. `follow-used-entities` implemented, open: device checks |
| 4 Cutover | Not started |

Fixes on `main` to make again on the branch: none yet.
