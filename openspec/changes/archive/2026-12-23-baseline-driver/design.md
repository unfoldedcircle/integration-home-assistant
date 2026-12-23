# Design

## Context

Current State Analysis, measured against commit `f880057` (`main`, driver 0.20.0 plus the
`play_media` fix, `uc_api` 0.27.1, the OpenSpec setup and the conversion of the media position
time):

- 72 Rust source files in `src/`, 17,776 lines.
  - `src/client` (39 files, 12,436 lines): the Home Assistant WebSocket client and the conversion
    of entities and commands. `src/client/entity` (5,532 lines) converts Home Assistant entities
    to entities of the Remote, `src/client/service` (2,363) converts commands to Home Assistant
    service calls, `src/client/assist` (236) runs Assist pipelines.
  - `src/controller` (10 files, 2,315 lines): sessions of Remotes, requests and events of the
    Integration API, the setup flow (`src/controller/handler/setup.rs`, 778 lines).
  - `src/server` (8 files, 950 lines): the WebSocket server and the advertisement on the network.
  - `src/configuration.rs` (529 lines): the settings and where they come from.
  - `src/bin` (2 files, 541 lines): the tools `ha-test` and `voice-command`.
- 666 unit tests and 16 connection tests (`tests/ha_connection.rs`, against a fake Home Assistant
  WebSocket server). The unit tests cover the conversion of entities and commands, the validation
  of the address in the setup, the clock difference to Home Assistant and three cases of the
settings. Nothing covers the WebSocket
  server, the handling of requests and events of a Remote, the setup flow as a whole, the
  stored settings, voice or the advertisement.
- 46 issues, 12 of them open. Besides this change, 2 pull requests are open: #142 and #147.
- Behaviour that is not in this repository: the Unfolded Circle component for Home Assistant,
  which answers the `unfoldedcircle/…` messages of the driver and provides the connection data
  through the Remote.

There are no living specs and no ADR other than 0001.

## Goals / Non-Goals

**Goals:**

- One spec per capability of the proposal, in terms a user, a Remote or Home Assistant can
  observe.
- Every requirement traceable to code, an issue, a pull request or a test.
- Every known defect and open request decided, so the baseline neither turns a defect into a
  requirement nor loses it.
- What an existing installation relies on is stated first and explicitly: entity identifiers,
  the stored settings and the driver identifier.
- Requirements precise enough to be turned into tests.

**Non-Goals:**

- Changing the driver.
- Describing how the driver is built on the SDK. That is the design of the changes of the move.
- Specifying the SDK. What a Remote sees of the Integration API itself (authentication, message
  framing, the requests for the driver's metadata) is specified in integration-rust-sdk.
- Specifying the Home Assistant component. The baseline states what the driver sends to it and
  expects from it.

## Decisions

**One baseline change, written in batches.** The capabilities belong together and are archived
together, so the living specs appear complete. Review happens per batch, one pull request per
batch; the change stays open on `main` until the last batch has merged. Alternative: one change per capability; rejected, because nineteen changes
with a design and tasks each add nothing.

**The baseline states what driver 0.20.x does; a fix is a later delta** (maintainers,
2026-12-23). `main` stays the release branch, so the living specs on it have to be true for the
code next to them. A known defect is not written as a requirement, and neither is its fix:
`dispositions.md` records the defect with the decision "Fix" and where the fix is expected, and
the change that makes it, a change of the move to the SDK or a patch on `main`, carries the
requirement as a spec delta. So every deliberate difference of the driver on the SDK is visible
in a change. Where a behaviour with a defect cannot be left out, the requirement states what the
driver does and the disposition marks it. Alternative: state the intended behaviour in the
baseline, as integration-androidtv did for a driver that was replaced as a whole; rejected,
because the specs on `main` would claim behaviour the released driver does not have.

**Driver-specific behaviour only towards the Remote** (maintainers, 2026-12-23). The SDK will
implement the Integration API, and its specs define it. The baseline states what is specific to
this driver: entities, their identifiers, features, attributes and commands, the setup pages,
the stored settings, the driver identifier, what the driver does on standby. It names generic
Integration API behaviour only where this driver deviates from the API or where the SDK must
preserve something.

**The Home Assistant side is specified at the wire.** The Home Assistant connection stays in the
driver after the move. It is specified as what is exchanged with Home Assistant: authentication,
requests and their answers, subscriptions, the heartbeat. The messages of the Home Assistant
component are part of it and are kept exactly (maintainers, 2026-12-23).

**Files are behaviour where an upgrade reads them.** The stored settings and the files with
connection data provided by the Remote are specified with their names and formats, because a
later version must read what an earlier one wrote.

**Data is not specified.** The translated texts, such as those of the setup pages, are data. A
spec states that they exist, their languages, and one or two scenarios as examples.

**Two companion files.** `traceability.md` and `dispositions.md` sit next to the artifacts of the
schema. They are working documents of this change and are archived with it; the living specs do
not refer to them.

**Batches.** The capabilities and the batches were agreed by the maintainers on 2026-12-23.

| Batch | Capabilities |
|---|---|
| 1 | `driver-configuration` |
| 2 | `entity-catalog`, `driver-setup` |
| 3 | `home-assistant-connection`, `connection-lifecycle` |
| 4 | `switch-entity`, `button-entity`, `light-entity`, `cover-entity`, `climate-entity` |
| 5 | `sensor-entity`, `number-entity`, `select-entity`, `remote-entity` |
| 6 | `media-player-entity`, `media-browsing`, `voice-assist` |
| 7 | `driver-runtime`, `packaging-release` |

## Risks / Trade-offs

- [A requirement describes what the code looks like, not what it does] → Requirements are checked
  against the rule "could the implementation change without this changing?"; source locations
  appear only in `traceability.md`.
- [Behaviour that the driver gets from its own Integration API server is lost, because the
  baseline leaves the generic API to the SDK] → Each batch lists where the driver deviates from
  the API as a requirement or a disposition; batch 7 closes with a comparison of the server's
  settings against the SDK's.
- [A defect is written as a requirement by accident, and the move to the SDK then has to
  reproduce it] → Every requirement that rests on a quirk has a disposition, and the review of a
  batch reads the dispositions first.
- [Specs change on `main` and on the branch of the move to the SDK, and a merge conflicts] →
  `main` is merged into that branch regularly; a conflict is limited to the requirement both
  sides changed.
- [The baseline misses a fix made on `main` while it is written] → The Current State Analysis
  names its commit; a later fix on `main` that changes behaviour is added to the batch that
  covers it, or as a spec delta after the archive.
- [Behaviour that depends on a Home Assistant version or on the component cannot be verified from
  the code] → A requirement that rests on one report names it in the traceability; it becomes a
  device check when the requirement is tested.
- [An internal detail of how the driver is run on the Remote gets into a public spec] → The specs
  name the settings the driver reads and the README documents, never the values a firmware sets.

## Migration Plan

Nothing is deployed. Verification of this change is `openspec validate --strict` and the review of
each batch by a maintainer. The requirements are verified against an implementation in the
changes that follow.
