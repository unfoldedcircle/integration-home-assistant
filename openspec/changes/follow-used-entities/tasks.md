# Tasks

At the end of each group: the verification lines of `openspec/config.yaml`. Group 1 comes first, except that 2 and 3 do not need the SDK and can start before 1.2 is done. 2 and 3 are independent of each other. 4 needs both, 5 needs 4.

## 1. Gates

- [x] 1.1 **Gate:** the changes `entity-catalog`, `entities-values` and `speaker-groups` are archived. `openspec validate follow-used-entities --strict` then reports no delta that an archive would refuse.
- [x] 1.2 **Gate:** the SDK has a list of entities for a part of a hub that makes it loaded, and a refresh for a request that waited for the load (design, "What the SDK provides, and what it does not"). [#253](https://github.com/unfoldedcircle/integration-rust-sdk/issues/253), P17 in section 5 of `docs/sdk-migration/PLAN.md`. `Cargo.toml` has the revision `e04c7f8` of both crates.
- [x] 1.3 FU-1, FU-2 and FU-3 of the design are decided.

## 2. Client (`crates/ha-client`)

- [x] 2.1 The reader of the short form, with the kept last states (D2). Unit tests: a first event; changed, new and removed attributes; a state alone; an `a` event later; `r`; a change of an entity that is not known; `lu` and `lc` as the time; a first event without a time.
- [x] 2.2 The own subscription in the core (D1): `subscribe_entities` in the place of `state_changed`, replaced when the set changes, none for an empty set, without `entity_ids` for all, ended when the component is found. Unit tests: each of these; an event of an ended subscription; a set that changes before the answer; a refused subscription closes with 1007, and `unknown_command` names the versions (D7); no first event within 60 seconds; the voice assistant among the used entities is not named and not missing, and alone it gives no subscription.
- [x] 2.3 The events of the client: the first states with the named entities that are missing; whether a Remote is subscribed to all. The connection tests against `fake-ha`.

## 3. Simulated Home Assistant (`crates/fake-ha`)

- [x] 3.1 `subscribe_entities` as Home Assistant has it: all entities for no or an empty `entity_ids`, `a` for a named entity that is added later, `r`, `lc` and `lu`. The requests it got can be counted by type. Tests of its messages.

## 4. Catalog and connection (`crates/intg-hass`)

- [x] 4.1 The used entities of a connection (D3): given with the new list of the SDK, a used entity that is missing removed, an empty list for no used entity, `replace_all` for a Remote that subscribed to all.
- [x] 4.2 The requests of a Remote (D4): `get_states` for each request for the available entities, nothing for the entity states, the subscription again for what is outdated.
- [x] 4.3 Display information and pipelines kept in the connector (D5): used at once, read once in the background, the subscription again when they differ, kept over a repeated setup. Tests with the simulated Remote (5.1).
- [x] 4.4 The followed players without the component (D6), also when a used player gets its state after the first states. The clock from the time of a change.
- [x] 4.5 `RemoteView`: a Remote that subscribed to all, apart from one that uses nothing. Unit tests.
- [x] 4.6 The connection is reported, and the client given to the command handlers, at `Event::Authenticated` (D8). The catalog still starts at `Event::Ready`.

## 5. Verification

- [x] 5.1 Tests with the simulated Remote, without the component: a wake-up sends no `get_states` and gives the states of the used entities; a used entity removed during the standby; a new used entity gets its current state; a request for the available entities right after a setup, and while connecting; a Remote that subscribes while the driver connects; the commands of a light and a number after a repeated setup; an entity added to Home Assistant; an empty state; the component found later; a Remote subscribed to all; a command right after `auth_ok`, before the answer about the component, with and without it; a Remote that uses the voice assistant with other entities, and alone.
- [x] 5.2 With the component: the messages are the same as before this change, except that a command can come before the answer about the component.
- [x] 5.3 `CHANGELOG.md` (changed, with the required Home Assistant version as breaking), the README ("Home Assistant requirements": 2022.4, and the note on very large installations), `docs/sdk-migration/DIFFERENCES.md` and the progress in `docs/sdk-migration/PLAN.md`.

## 6. Device checks (maintainers)

On a Remote, without the component, against a Home Assistant with more than 500 entities.

- [ ] 6.1 The time from the wake-up to the first state on the screen, and to a command that is sent, before and after this change. The messages of Home Assistant in the log: no `get_states`.
- [ ] 6.2 The web configurator: the list of available entities is complete, also right after the setup; an entity added in Home Assistant is in it after a reload; a new entity that is added to the Remote has its current state.
- [ ] 6.3 A media player that plays: the position runs correctly after a wake-up. A sensor whose precision was changed during the standby.
- [ ] 6.4 A speaker group with a player the Remote does not use.
- [ ] 6.5 With the component: nothing is different.
- [ ] 6.6 The oldest Home Assistant that is at hand, and the current one.
