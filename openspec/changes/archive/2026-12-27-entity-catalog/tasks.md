# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`.

## 1. Client (`crates/ha-client`)

- [x] 1.1 The event `Removed` for a state change without a new state, with unit tests.

## 2. Entities (`crates/intg-hass/src/entities/`)

- [x] 2.1 `mod.rs`: the domains, the name, the way of a command to Home Assistant (D6).
- [x] 2.2 `switch.rs` and `button.rs`: conversion and commands, with unit tests from those of today.

## 3. Catalog (`crates/intg-hass/src/catalog.rs`)

- [x] 3.1 The list, changes, removed and chosen entities (D1, D2, D4).
- [x] 3.2 Requests of a Remote (D3), the name and the entities of the Remote (D5).
- [x] 3.3 Tests with and without the component: domains, an empty Home Assistant, changes, new, renamed and removed entities, a standby, a slow and a refused answer, the commands, chosen entities, a component that is found later.
- [x] 3.4 `tests/component.rs`: the name of the Remote, several Remotes, a request without an answer, an entity that is used from now on.
- [x] 3.5 The cost of a list and of a change with 5,000 entities, recorded in the design.
- [x] 3.6 Compare with the released driver on a real Home Assistant, reading only; recorded in the design.
- [x] 3.7 Progress and the moved parts in `docs/sdk-migration/PLAN.md`. No `CHANGELOG.md` entry before the driver can be used (M8).

## 5. With the archive of this change

- [x] 5.1 The purpose of the living spec `entity-catalog` says that the driver has no list of its own: correct it by hand, a delta cannot.

## Workflow follow-up

### 4. Device checks (maintainers, with a Remote; can wait for M7)

Open when this change was archived. They are tracked, with their results, in [docs/sdk-migration/DEVICE-CHECKS.md](../../../../docs/sdk-migration/DEVICE-CHECKS.md), and are a condition of gate G2.

- 4.1 The first setup of entities: the list, adding several entities one after the other, with and without the component.
- 4.2 An entity in use is removed from Home Assistant and added again: unavailable, then usable.
- 4.3 Restart Home Assistant while the Remote is awake: what the user interface shows until all entities are back (EC-1).
- 4.4 Standby and wake-up with the button of an entity; how often the log shows more than one attempt (EM-13).
- 4.5 With the component and two Remotes: both keep their entities.
