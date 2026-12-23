# Home Assistant integration: plan of the move to the Rust integration SDK

| | |
|---|---|
| **Status** | Accepted 2026-12-23 |
| **Decision** | [ADR 0002](../adr/0002-move-the-driver-to-the-rust-integration-sdk.md) |
| **Baseline** | Driver 0.20.0 with the fixes on `main` up to `aac289a`; living specs in [openspec/specs/](../../openspec/specs/) (19 capabilities, 350 requirements) |
| **Target** | `ucr-integration` ([integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk), `672ca83` when this was written), Tokio, no Actix |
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
  `sdk-migration` regularly (no rebase, no force push once a pull request exists). A fix on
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
| Build | Static musl executable for the Remote (aarch64) and for Linux x86-64; the container image stays |
| Version | The manifest is the source, with a tag check in the build |
| Checks | `cargo fmt`, `cargo clippy --all-targets`, `cargo test`, `cargo deny`, header check, OpenSpec validation |

## 4. Stages

```
Stage 0  This plan and ADR 0002 on main; the branch sdk-migration
Stage 1  SDK prerequisites (issues, then changes in the SDK)        ─┐
Stage 2  Spikes: entity model, build                                 ├─ parallel
Stage 3a Migration changes that need no SDK change: M1 … M4          ─┘
   ── Gate G1: spike ADRs accepted, SDK prerequisites P1–P5 available ──
Stage 3b Migration changes on the SDK: M5 … M10
   ── Gate G2: parity, upgrade, device checks ──
Stage 4  Cutover and release (M11)
```

## 5. Prerequisites outside this repository

Each becomes an issue with the concrete case of this driver. Who fixes it where is decided by
the maintainers.

| # | Needed | The case in this driver | Baseline | Needed by |
|---|---|---|---|---|
| P1 | The entities a Remote subscribed to, for a driver | Sent to the Home Assistant component: `entities` in `unfoldedcircle/event/entities/subscribe`, `entity_ids` in `unfoldedcircle/entities/states` | `home-assistant-connection`, `entity-catalog` | M6 |
| P2 | An identity of a Remote, its host name | The `client_id` of every message to the component | `entity-catalog` ("A Remote is named by its host name") | M6 |
| P3 | A sign that an awake Remote is connected, without a subscription; or a way to produce available entities on request | A new installation has no subscription: with the SDK's "wanted" alone the driver never connects and offers no entity | D-EC-5, D-CL-4 | M5, M6 |
| P4 | Many entities: adding and replacing in bulk, without one message per entity | A Home Assistant with thousands of entities; measured in spike S1 | D-EC-5, D-EC-15 | M6 |
| P5 | The language of a Remote outside a setup | Translation of sensor text values, and names from catalogs | D-SE-8 | M6, M7b |
| P6 | The `timeout` of a voice command, for the driver | Forwarded to the Assist pipeline of Home Assistant | D-VA-7 | M9 |
| P7 | The same `uc_api` tag in the SDK and in the driver | The SDK pins v0.27.0, the driver v0.27.1 | — | M1 |
| P8 | A tagged release of `ucr-ws-client` with its Tokio client | The driver pins v0.3.0, the Actix client | — | M3 (pin by `rev` until then) |
| P9 | A released SDK | Gate of the final release | ADR 0002 item 7 | M11 |

Not prerequisites, because the SDK has them: a token for an external driver
(`IntegrationBuilder::auth_token`, read by the driver from an environment variable, D-DR-11);
an own connection loop that stays connected through standby (`DeviceHandle::wanted`,
`set_connection` and `supervisor::RetryPolicy`, D-CL-5); media identifiers up to 2048
characters (D-MB-11).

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
| **M1** `sdk-workspace` | The workspace of section 3; the driver of today moved to `crates/legacy` unchanged; lints, release profile, toolchain, `tracing`; a skeleton `intg-hass` on the pinned SDK that answers the version and metadata requests from the embedded `driver.json`; CI (fmt, clippy, test, deny, headers, OpenSpec); version from the manifest with a tag check; packaging per S2 with a preview identifier | `packaging-release` MODIFIED (D-PK-1, 2, 3, 6, 7, 8), `driver-runtime` MODIFIED (D-DR-2, D-DR-3) | S2, P7 |
| **M2** `ha-simulation` | `fake-ha`: the fake server of `tests/ha_connection.rs` as a crate, extended to states, events, services, the component's messages, media browsing and an Assist pipeline, scripted and with recorded activity | none (test tooling) | M1 |
| **M3** `ha-client` | `ha-client` on Tokio: a protocol core without I/O (authentication, identifiers, requests, subscriptions, component detection, heartbeat, reconnect state machine with injected time) and a Tokio layer on `ucr-ws-client`; a typed API with events on a channel; the connection tests ported; a better check for the component | `home-assistant-connection` MODIFIED (D-HA-3), ADR 0005 (client crate with a core without I/O) | M2, P8 |
| **M4** `settings-store` | The stored settings read as they are without the `config` crate; written as a whole file; the token files; the named environment variables; fixtures of every stored format | `driver-configuration` MODIFIED (D-DC-4, D-DC-9, D-DR-1, D-DR-7) | M1 |
| **M5** `connection-lifecycle` | The Home Assistant connection in the driver on the SDK: when it connects and disconnects, the retry policy from the settings, standby with and without `disconnect_in_standby`, a rejected token, availability instead of the device state, a command held while connecting | `connection-lifecycle` MODIFIED (D-CL-1 to D-CL-9, D-EC-16, D-DS-11), ADR 0006 (lifecycle on the SDK) | M3, M4, S1, P3 |
| **M6** `entity-catalog` | The entities of Home Assistant in the SDK per ADR 0003: offered, changed, removed; the path with the component; names; the voice assistant entity as a placeholder | `entity-catalog` MODIFIED (D-EC-5 to D-EC-12), `sensor-entity` (D-SE-8) | M5, P1 to P5 |
| **M7a** `entities-basic` | Switch, button, light, cover, climate, select as typed entities: features, attributes, commands; the unit tests carried over | the six capabilities MODIFIED where a disposition says so (D-LT-6, D-CM-3, D-CM-6, D-SW-3 …) | M6 |
| **M7b** `entities-values` | Sensor and number: device classes, values, precision, translations, the kept number state | `sensor-entity`, `number-entity` MODIFIED (D-NU-1, D-SE-8) | M6, P5 |
| **M7c** `remote-entity` | The remote entity and its commands | `remote-entity` MODIFIED (D-RM-6) | M6 |
| **M7d** `media-player` | The media player with its attributes and commands, the media position time, browsing and searching through the SDK's media browser | `media-player-entity`, `media-browsing` MODIFIED (D-MP-5, D-MP-13, D-MB-3, D-MB-4, D-MB-7, D-MB-13) | M6 |
| **M8** `setup-flow` | The setup as a flow of the SDK: the checkbox `expert`, the address page that checks the connection, the expert settings after it, input shown again with its error, one set of limits, the page for connection data of the Remote, texts from catalogs in every language of the Remote | `driver-setup` MODIFIED (D-DS-2 to D-DS-10) | M4, M5 |
| **M9** `voice-assist` | The voice assistant entity with profiles, a voice session of the SDK with the Assist pipeline, events and errors, the end of a session when a connection ends | `voice-assist` MODIFIED (D-VA-3, D-VA-6, D-VA-12 to D-VA-14, D-VA-16) | M6, P6 |
| **M10** `runtime-and-release` | Environment and token of an external driver, advertisement, tracing, the tools as a crate, the container image, README and documentation | `driver-runtime`, `packaging-release` MODIFIED (D-DR-5, D-DR-8, D-DR-11 to D-DR-19, D-PK-4, D-PK-5) | M7, M8, M9 |
| **M11** `cutover` | Gate G2; the real identifier and name; `crates/legacy` and Actix removed; a maintenance branch off `main`; `sdk-migration` merged into `main`; release | `packaging-release` MODIFIED | all, P9 |

Order: M1 first. M2, then M3; M4 next to them. S1 and the SDK prerequisites run meanwhile.
After gate G1: M5, M6, then M7a to M7d, M8 and M9 in parallel, then M10 and M11.

Speaker groups (#142, D-MP-1) use the support of the SDK and are a change of their own during or
after the move; they are not a gate.

## 8. Verification

| Level | What |
|---|---|
| Unit | The conversions with the test vectors of today; the protocol core of the client without I/O and with injected time; settings with fixtures |
| Client | `ha-client` against `fake-ha`: every connection test of today, the component path, failures |
| Driver | `intg-hass` in process with the SDK's `TestRemote` on one side and `fake-ha` on the other; `SetupScript` for the setup; paused Tokio time for delays |
| Parity | The same scripted scenarios against `crates/legacy` and `intg-hass`, both on `fake-ha`; the messages a Remote gets are compared, and every difference is a delta of a change or a defect |
| Upgrade | Stored settings of every released format, and the token files, load with the same result |
| Server | The driver against a real Home Assistant with a scripted Remote, as done for the fixes of the baseline |
| Device | A checklist per change, run by the maintainers with a Remote and recorded in the change |

**Gate G2**, all required for the final release:

- Every baseline requirement is covered by a test or a signed-off device check; every difference
  is a delta in an archived change.
- An installation of the released driver upgrades in place: same entities, no new setup, also
  with connection data provided by the Remote.
- The parity scenarios pass; the differences left are the decided ones.
- Standby and wake-up, and a reconnect over several days, on a Remote.
- Size and memory at rest are not worse than the driver of today.
- The SDK is a released version (P9).

## 9. Decisions

Taken (maintainers, 2026-12-23; the dispositions of the baseline have the details):

| Decision | Where |
|---|---|
| The protocol of the Home Assistant component is kept exactly | `home-assistant-connection` |
| The device state, who gets a change, changes after standby, strict input: the SDK's behaviour | D-CL-1, D-EC-11, D-EC-12, D-LT-6 |
| A static musl executable; the container image stays; a workspace; `cargo deny`; the version from the manifest; a preview identifier for pre-releases | D-PK-1 to D-PK-8 |
| No read-only YAML file; no general `UC_` rule; no secure listener; no system mDNS library; authentication of the SDK | D-DR-1, 7, 8, 11, 15 |
| The setup checks the connection, shows errors on the page, texts from catalogs; the checkbox stays `expert` | D-DS-2 to D-DS-7 |
| Reconnect delays stay settings; the attempt limit goes; `disconnect_in_standby` stays | D-CL-5, 7, 8 |
| Speaker groups with the SDK's support, not in the driver of today | D-MP-1 |

Questions of this plan, decided with it:

| # | Question | Decision | Used by |
|---|---|---|---|
| Q1 | Identifier and name of pre-releases | `hass_rs`, "Home Assistant (Preview)". A pre-release then has its own configuration directory, and the Home Assistant component, which files its connection data under `hass`, does not reach it: the upgrade and the component are tested with fixtures and with a release candidate under `hass` | M1 |
| Q2 | Version line | `0.30.0-alpha.N`, `-beta.N`, `-rc.N`, `0.30.0`; `0.20.x` and `0.2x` stay for `main` | M1 |
| Q3 | Typed entities of the SDK for every entity type, or raw ones for some | Typed everywhere: it gives the SDK's strict input (D-LT-6), and this driver is the SDK's acceptance test. S1 tries both with the light and confirms it in ADR 0003 | S1 |
| Q4 | The driver of today as `crates/legacy` until the cutover | Yes (ADR 0002 item 5) | M1 |
| Q5 | Who files and fixes P1 to P7 | Issues drafted from this plan; fixed in the SDK repository | Stage 1 |

## 10. Risks

| Risk | Mitigation |
|---|---|
| The SDK changes for the entity model take long | M1 to M4 and S1 do not depend on them; G1 names exactly P1 to P5 |
| Thousands of entities are too much for the registry of the SDK | S1 measures before M6 is designed; P4 |
| A fix on `main` is lost in the rewritten code | `crates/legacy` takes the merge; section 11 lists the fixes to make again; the parity scenarios run against both |
| A rewritten conversion differs from today | The unit tests are carried over with their vectors; parity scenarios on `fake-ha` |
| Behaviour that only a Remote or a real Home Assistant shows | A run against a real Home Assistant per change; device checks by the maintainers |
| The component path cannot be tested with a pre-release (Q1) | The component is simulated in `fake-ha`; a release candidate under `hass` |
| Voice has no tests today | M2 simulates an Assist pipeline; M9 brings the first tests |

## 11. Progress

| Stage | State |
|---|---|
| 0 Plan and ADR 0002 | Done 2026-12-23; the branch `sdk-migration` exists |
| 1 SDK prerequisites | Not started |
| 2 Spikes | S1 and S2 started 2026-12-23 |
| 3 Migration changes | Not started |
| 4 Cutover | Not started |

Fixes on `main` to make again on the branch: none yet.
