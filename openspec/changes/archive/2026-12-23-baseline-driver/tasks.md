# Tasks

Each batch is one pull request: write the specs, add the rows to `traceability.md` and
`dispositions.md`, run `npx @fission-ai/openspec@2.4.1 validate baseline-driver --strict`, review
by a maintainer, decide every disposition marked "Open".

## 1. Batch 1 — form

- [x] 1.1 `proposal.md`, `design.md`, `adr.md`
- [x] 1.2 Spec `driver-configuration`
- [x] 1.3 Traceability and dispositions for `driver-configuration`
- [x] 1.4 Review: the form of specs, traceability and dispositions is agreed; the list of capabilities and the batches are agreed (2026-12-23)
- [x] 1.5 Dispositions D-DC-1 (Fix) and D-DC-3 (Keep) decided on 2026-12-23; D-DC-7 confirmed against the Core-API and the Home Assistant component

## 2. Batch 2 — entities offered and setup

- [x] 2.1 Spec `entity-catalog`
- [x] 2.2 Spec `driver-setup`
- [x] 2.3 Traceability and dispositions
- [x] 2.4 Review; the open dispositions were decided as proposed on 2026-12-23: D-EC-5, D-EC-6, D-EC-7, D-EC-11, D-EC-12, D-EC-13, D-EC-16 and D-DS-2 to D-DS-11

## 3. Batch 3 — Home Assistant connection

- [x] 3.1 Spec `home-assistant-connection`, the WebSocket API at the wire, with the messages of the Home Assistant component
- [x] 3.2 Spec `connection-lifecycle`
- [x] 3.3 Traceability and dispositions
- [x] 3.4 Review; the open dispositions were decided as proposed on 2026-12-23: D-HA-4, D-HA-5, D-CL-4, D-CL-5, D-CL-6, D-CL-7, D-CL-8; D-HA-3 is a fix with the move to the SDK

## 4. Batch 4 — entity types 1

- [x] 4.1 Specs `switch-entity`, `button-entity`, `light-entity`, `cover-entity`, `climate-entity`
- [x] 4.2 Traceability and dispositions
- [x] 4.3 Review; the open dispositions were decided as proposed on 2026-12-23: D-LT-6, D-CM-2, D-CM-3, D-CM-4, D-CM-6; D-CV-2 and D-LT-2 were decided and fixed the same day

## 5. Batch 5 — entity types 2

- [x] 5.1 Specs `sensor-entity`, `number-entity`, `select-entity`, `remote-entity`
- [x] 5.2 Traceability and dispositions
- [x] 5.3 Review (D-RM-6 was decided with D-LT-6 on 2026-12-23)

## 6. Batch 6 — media and voice

- [x] 6.1 Specs `media-player-entity`, `media-browsing`, `voice-assist`
- [x] 6.2 Traceability and dispositions
- [x] 6.3 Review; decided on 2026-12-23: D-MP-1 (PR 142, deferred to the SDK) and D-VA-6; D-MB-1 (PR 147) stays open with the maintainers' approval until the contributor has answered

## 7. Batch 7 — runtime and release

- [x] 7.1 Spec `driver-runtime`, with the comparison of the server's settings against the SDK's
- [x] 7.2 Spec `packaging-release`
- [x] 7.3 Traceability and dispositions
- [x] 7.4 Review; the open dispositions were decided as proposed on 2026-12-23: D-DR-7, D-DR-8, D-DR-11, D-DR-15, D-PK-4, D-PK-5, D-PK-6, D-PK-7, D-PK-8

## 8. Completion

- [x] 8.1 Every disposition is decided, except D-MB-1 (pull request 147, waits for the answer of its contributor), which stays open with the maintainers' approval of 2026-12-23
- [x] 8.2 Every open issue and open pull request of the repository appears in `dispositions.md` (checked 2026-12-23: the 11 open issues and the pull requests 142 and 147; #9 was closed by PR 159)
- [x] 8.3 `validate --changes --strict` passes
- [x] 8.4 `CHANGELOG.md`: no entry for the baseline, nothing a user notices; the fixes it led to have their own entries
- [x] 8.5 Every batch merged to `main` (pull requests 151, 152, 154, 156, 160, 162, 164), then the change archived in a pull request of its own
