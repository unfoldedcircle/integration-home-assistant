# Tasks

Phases 1 and 2 come first. Phases 3, 4 and 5 change different files and can run in parallel. Phase 6 needs all
of them. At the end of every phase these pass: `cargo fmt --all -- --check`,
`cargo clippy --locked --workspace --all-targets --features uc-intg-hass/mdns-sd,uc-intg-hass/audio -- -D warnings`,
`cargo test --locked --workspace --features uc-intg-hass/mdns-sd`, `tools/check-headers.sh`.

The crate's own tests use a plain WebSocket client and check the whole message, not only the fields the driver
reads.

## 1. The server

- [ ] 1.1 Add `crates/fake-ha` with the dependencies of the proposal (design D1); verify that `Cargo.lock` gets no other package and no other version, and that `cargo deny --locked check` and the list of third-party licences are unchanged.
- [ ] 1.2 Connection, authentication, the rules for `id` and `type`, `ping` (design D2, D3); test each row, also a wrong token, a reused `id`, and an unknown message followed by one with the same `id`.
- [ ] 1.3 The record and `expect` (design D5); test the order over two connections, the message of a failed `expect`, and that a token is not in the record.
- [ ] 1.4 Faults (design D4); test each, also a held answer that is released after a later request was answered.
- [ ] 1.5 Serve a given byte stream (design D7); test a request with paused Tokio time over `tokio::io::duplex`, with a timer of the client running.

## 2. Entities

- [ ] 2.1 States, `subscribe_events`, `unsubscribe_events`, `get_states` (design D3); test a new, a changed and a removed entity, two subscriptions, and the timestamps with an offset.
- [ ] 2.2 `call_service`; test a known and an unknown service, and that the state does not change by itself.
- [ ] 2.3 `config/entity_registry/list_for_display` and `frontend/get_translations`; test an entity with and without `dp` and `tk`, and two languages.

## 3. The component

- [ ] 3.1 The messages of `unfoldedcircle/…` (design D3); test each row, also that the component appears on an open connection, the media player event after a subscription, the missing `time_fired`, and an unsubscription of an unknown identifier.
- [ ] 3.2 The entities chosen for a Remote; test an empty list, a listed entity that was not chosen, an unknown `client_id`, and the event when a user chooses entities.

## 4. Media

- [ ] 4.1 `media_player/browse_media`, `media_player/search_media`, `media_source/search_media` (design D3); test the top level, one item, an empty result and each error.

## 5. Voice

- [ ] 5.1 The pipelines and a run (design D6); test a run to `intent` and one to `tts`, a failure in each stage, an unknown pipeline, two runs after each other with their handler numbers, and audio for an unknown handler.

## 6. The driver of today

- [ ] 6.1 Run it in a test (design D8); verify the connection, a rejected token, a lost connection, and standby with wake-up.
- [ ] 6.2 Without the component: the available entities, the entity states, a state change, a command.
- [ ] 6.3 With the component: the subscription with the name of the Remote, a state change, the entities chosen in Home Assistant.
- [ ] 6.4 A sensor with a display precision and a translated state; browsing and searching media.
- [ ] 6.5 A voice session to the spoken answer, and one that ends with an error.
- [ ] 6.6 Record in `design.md` each difference between the simulation and the living specs that came up, and how it was resolved.

## 7. Follow-up in this change

- [ ] 7.1 Compare the form of the answers with a real Home Assistant: the names and types of the members of `get_states`, the display list, the translations, the pipelines and the top level of a media player. Read only, no names or values of the installation in the repository. Record the version and the result in `design.md`.
- [ ] 7.2 Update section 3 and the progress in `docs/sdk-migration/PLAN.md`, and name the crate and the versions it follows in `CONTRIBUTING.md`. No `CHANGELOG.md` entry: users notice nothing.

## Workflow follow-up

- Archive the change in a pull request of its own after the implementation has merged.
