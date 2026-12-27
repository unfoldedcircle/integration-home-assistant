// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

use serde_json::json;

use super::*;

fn entity(id: &str, state: &str, attributes: Value) -> EntityState {
    EntityState {
        entity_id: id.into(),
        state: state.into(),
        attributes: attributes.as_object().expect("an object").clone(),
    }
}

fn player(state: &str, attributes: Value) -> EntityState {
    entity("media_player.a", state, attributes)
}

/// What an event tells that only has these states, without times.
fn states(entities: impl IntoIterator<Item = EntityState>) -> ShortEvent {
    let changed = entities.into_iter().map(|entity| ShortChange {
        entity,
        time_fired: None,
    });
    ShortEvent {
        first: false,
        changed: changed.collect(),
        removed: Vec::new(),
    }
}

/// The same as the first states of a subscription.
fn first_states(entities: impl IntoIterator<Item = EntityState>) -> ShortEvent {
    ShortEvent {
        first: true,
        ..states(entities)
    }
}

/// The states after the first event of a player that plays.
fn playing() -> ShortStates {
    let mut known = ShortStates::default();
    known.take(&json!({"a": {"media_player.a": {
        "s": "playing",
        "a": {"volume_level": 0.4, "media_title": "x"},
    }}}));
    known
}

#[test]
fn the_first_event_has_the_states_without_a_time() {
    let mut known = ShortStates::default();
    let first = known.take(&json!({"a": {
        "switch.desk_lamp": {"s": "off", "a": {}, "c": "1", "lc": 1798366896.5},
        "light.kitchen": {
            "s": "on", "a": {"brightness": 128}, "c": "2", "lc": 1.5, "lu": 2.5,
        },
    }}));
    let expected = first_states([
        entity("light.kitchen", "on", json!({"brightness": 128})),
        entity("switch.desk_lamp", "off", json!({})),
    ]);
    assert_eq!(first, expected);
    assert!(known.knows("light.kitchen"));
    assert!(known.knows("switch.desk_lamp"));
    assert!(!known.knows("light.removed"));
}

#[test]
fn changed_new_and_removed_attributes_are_added_to_the_last_state() {
    let mut known = playing();
    let change = known.take(&json!({"c": {"media_player.a": {
        "+": {"a": {"volume_level": 0.2, "muted": false}},
        "-": {"a": ["media_title"]},
    }}}));
    let expected = player("playing", json!({"volume_level": 0.2, "muted": false}));
    assert_eq!(change, states([expected]));
    // A further change starts from there.
    let change = known.take(&json!({"c": {"media_player.a": {"-": {"a": ["muted"]}}}}));
    let expected = player("playing", json!({"volume_level": 0.2}));
    assert_eq!(change, states([expected]));
}

#[test]
fn a_state_alone_keeps_the_attributes() {
    let mut known = playing();
    let change = known.take(&json!({"c": {"media_player.a": {"+": {"s": "idle"}}}}));
    let expected = player("idle", json!({"volume_level": 0.4, "media_title": "x"}));
    assert_eq!(change, states([expected]));
}

#[test]
fn an_entity_that_is_added_later_is_taken_with_its_whole_state() {
    let mut known = playing();
    assert!(!known.knows("light.hallway"));
    let added = known.take(&json!({"a": {"light.hallway": {"s": "off", "a": {}, "lc": 1.5}}}));
    assert_eq!(added, states([entity("light.hallway", "off", json!({}))]));
    assert!(known.knows("light.hallway"));
    assert!(known.knows("media_player.a"));
}

#[test]
fn a_removed_entity_is_forgotten() {
    let mut known = playing();
    let gone = known.take(&json!({"r": ["media_player.a"]}));
    let expected = ShortEvent {
        first: false,
        changed: Vec::new(),
        removed: vec!["media_player.a".into()],
    };
    assert_eq!(gone, expected);
    assert!(!known.knows("media_player.a"));
    let change = known.take(&json!({"c": {"media_player.a": {"+": {"s": "idle"}}}}));
    assert_eq!(change, ShortEvent::default());
}

#[test]
fn a_change_of_an_entity_that_is_not_known_is_ignored() {
    let mut known = playing();
    let change = known.take(&json!({"c": {"light.unknown": {"+": {"s": "on", "lu": 1.5}}}}));
    assert_eq!(change, ShortEvent::default());
    assert!(!known.knows("light.unknown"));
}

/// The time of a change with these members in `+`.
fn time_of_change(new: Value) -> Option<OffsetDateTime> {
    let event = json!({"c": {"media_player.a": {"+": new}}});
    let mut change = playing().take(&event);
    change.changed.pop().expect("a change").time_fired
}

fn nanoseconds(since_1970: i128) -> Option<OffsetDateTime> {
    Some(OffsetDateTime::from_unix_timestamp_nanos(since_1970).expect("a time"))
}

#[test]
fn the_time_of_a_change_is_the_last_update_or_else_the_last_change() {
    let update = time_of_change(json!({"lu": 1798366896.63952})).expect("a time");
    assert_eq!(update.unix_timestamp_nanos() / 1_000_000, 1_798_366_896_639);
    assert_eq!(
        time_of_change(json!({"lc": 1.5})),
        nanoseconds(1_500_000_000)
    );
    let both = json!({"lc": 1.5, "lu": 2});
    assert_eq!(time_of_change(both), nanoseconds(2_000_000_000));
    assert_eq!(time_of_change(json!({"s": "idle"})), None);
}

#[test]
fn a_time_that_is_none_is_left_out() {
    for odd in [
        json!("1.5"),
        json!(null),
        json!([1.5]),
        json!(1e300),
        json!(-1e300),
        json!(u64::MAX),
        json!(i64::MIN),
    ] {
        assert_eq!(time_of_change(json!({"lu": odd})), None, "{odd}");
        assert_eq!(time_of_change(json!({"lc": odd})), None, "{odd}");
        // The other one counts then.
        let time = time_of_change(json!({"lu": odd, "lc": 1.5}));
        assert_eq!(time, nanoseconds(1_500_000_000), "{odd}");
    }
}

#[test]
fn the_first_states_are_those_of_the_first_event_with_an_object_of_states() {
    let mut known = ShortStates::default();
    // What is not understood does not count.
    for odd in [
        json!(null),
        json!({}),
        json!({"a": []}),
        json!({"a": null, "r": ["light.a"]}),
        json!({"c": {"light.a": {"+": {"s": "on"}}}}),
    ] {
        assert!(!known.take(&odd).first, "{odd}");
    }
    assert!(known.take(&json!({"a": {"light.a": {"s": "on"}}})).first);
    assert!(!known.take(&json!({"a": {"light.b": {"s": "on"}}})).first);
    assert!(!known.take(&json!({"a": {}})).first);
}

#[test]
fn the_first_states_can_have_none_of_the_named_entities() {
    let mut known = ShortStates::default();
    assert_eq!(known.take(&json!({"a": {}})), first_states([]));
    assert!(!known.knows("light.a"));
    let added = known.take(&json!({"a": {"light.a": {"s": "on", "a": {}}}}));
    assert_eq!(added, states([entity("light.a", "on", json!({}))]));
}

#[test]
fn an_entry_that_is_no_object_is_left_out() {
    let mut known = ShortStates::default();
    let first = known.take(&json!({"a": {
        "light.a": 5, "light.b": null, "light.c": [], "light.d": "on", "light.e": {},
    }}));
    assert_eq!(first, first_states([entity("light.e", "", json!({}))]));
    for id in ["light.a", "light.b", "light.c", "light.d"] {
        assert!(!known.knows(id), "{id}");
    }
    // The last state of a known one stays.
    let mut known = playing();
    let added = known.take(&json!({"a": {"media_player.a": "off"}}));
    assert_eq!(added, ShortEvent::default());
    assert!(known.knows("media_player.a"));
}

#[test]
fn what_is_not_understood_says_nothing() {
    let mut known = playing();
    for odd in [
        json!(null),
        json!("a"),
        json!({"a": [], "c": 5, "r": {}}),
        json!({"a": {"no_dot": {"s": "on", "a": {}}}, "r": [5, null, "no_dot"]}),
    ] {
        assert_eq!(known.take(&odd), ShortEvent::default(), "{odd}");
    }
    // A change that is none leaves the state as it is.
    let unchanged = player("playing", json!({"volume_level": 0.4, "media_title": "x"}));
    for odd in [
        json!(1),
        json!({"+": 1, "-": 2}),
        json!({"+": {"s": 5, "a": []}, "-": {"a": "volume_level"}}),
        json!({"-": {"a": [5]}}),
    ] {
        let change = known.take(&json!({"c": {"media_player.a": odd}}));
        assert_eq!(change, states([unchanged.clone()]), "{odd}");
    }
    // A whole state without a text or attributes is an empty one.
    let added = known.take(&json!({"a": {"light.odd": {"s": 5, "a": []}}}));
    assert_eq!(added, states([entity("light.odd", "", json!({}))]));
}
