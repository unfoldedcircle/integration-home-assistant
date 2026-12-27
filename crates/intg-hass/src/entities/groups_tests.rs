// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::entities::tests::state;
use ucr_integration::entity::{EntityKind, MediaPlayer};

const LIVING: &str = "media_player.living_room";
const KITCHEN: &str = "media_player.kitchen";
const BEDROOM: &str = "media_player.bedroom";
const OFFICE: &str = "media_player.office";
const DOWNSTAIRS: &str = "media_player.downstairs";

/// Volume set and step, mute, and grouping.
const ALL: u64 = GROUPING | VOLUME_MUTE | VOLUME_STEP | 4;

fn registered(integration: &str) -> Registered {
    Registered {
        integration: integration.to_owned(),
        hidden: false,
    }
}

fn learn(groups: &mut Groups, id: &str, value: &str, given: Value) {
    let name = id.trim_start_matches("media_player.").replace('_', " ");
    let mut attributes = json!({"friendly_name": name, "supported_features": ALL});
    let all = attributes.as_object_mut().expect("an object");
    all.extend(given.as_object().expect("an object").clone());
    groups.learn(&state(id, value, attributes));
}

/// Three players of Music Assistant and one of HEOS, none of them grouped.
fn players() -> Groups {
    let mut groups = Groups::default();
    let ours = [LIVING, KITCHEN, BEDROOM].map(|id| (id.to_owned(), registered(MUSIC_ASSISTANT)));
    let other = (OFFICE.to_owned(), registered("heos"));
    groups.set_registry(ours.into_iter().chain([other]).collect());
    for id in [LIVING, KITCHEN, BEDROOM, OFFICE] {
        learn(&mut groups, id, "idle", json!({"group_members": []}));
    }
    groups
}

/// The living room leads the kitchen, with these volumes.
fn grouped(living: f64, kitchen: f64) -> Groups {
    let mut groups = players();
    volumes(&mut groups, living, kitchen);
    groups
}

fn volumes(groups: &mut Groups, living: f64, kitchen: f64) {
    for (id, level) in [(LIVING, living), (KITCHEN, kitchen)] {
        let given = json!({"group_members": [LIVING, KITCHEN], "volume_level": level});
        learn(groups, id, "playing", given);
    }
}

fn with_permanent_group() -> Groups {
    let mut groups = players();
    let entry = (DOWNSTAIRS.to_owned(), registered(MUSIC_ASSISTANT));
    groups.registry.extend([entry]);
    let given =
        json!({"group_members": [KITCHEN], "mass_player_type": "group", "volume_level": 0.3});
    learn(&mut groups, DOWNSTAIRS, "idle", given);
    groups
}

fn attributes(groups: &mut Groups, id: &str) -> Value {
    sent(groups.attributes(id, MediaPlayerUpdate::new()))
}

fn sent(update: MediaPlayerUpdate) -> Value {
    Value::Object(<MediaPlayer as EntityKind>::attributes(update))
}

fn ids(list: &Value) -> Vec<&str> {
    let list = list.as_array().expect("a list").iter();
    list.map(|player| player["entity_id"].as_str().expect("an identifier"))
        .collect()
}

fn list(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// The steps as texts, such as `join living_room [bedroom]`.
fn told(steps: Result<Steps, CommandError>) -> Vec<Vec<String>> {
    let short = |id: &str| id.trim_start_matches("media_player.").to_owned();
    let call = |call: Call| {
        let mut text = format!("{} {}", call.service, short(&call.entity_id));
        if let Some(players) = call.data["group_members"].as_array() {
            let players: Vec<String> = players
                .iter()
                .map(|p| short(p.as_str().expect("a value")))
                .collect();
            text.push_str(&format!(" {players:?}").replace('"', ""));
        }
        if let Some(source) = call.data["source_player"].as_str() {
            text.push_str(&format!(" from {}", short(source)));
        }
        text
    };
    let steps = steps.expect("steps").into_iter();
    steps
        .map(|step| step.into_iter().map(call).collect())
        .collect()
}

#[test]
fn the_members_have_names_and_the_leader_is_first() {
    let mut groups = grouped(0.4, 0.2);
    let expected = json!([
        {"entity_id": LIVING, "name": "living room"}, {"entity_id": KITCHEN, "name": "kitchen"},
    ]);
    assert_eq!(attributes(&mut groups, LIVING)["group_members"], expected);
    assert_eq!(attributes(&mut groups, KITCHEN)["group_members"], expected);
    assert_eq!(attributes(&mut groups, BEDROOM)["group_members"], json!([]));
}

#[test]
fn a_player_is_a_member_of_its_group_also_when_it_is_missing() {
    let mut groups = players();
    let given = json!({"group_members": [LIVING]});
    learn(&mut groups, KITCHEN, "playing", given);
    let kitchen = attributes(&mut groups, KITCHEN);
    assert_eq!(ids(&kitchen["group_members"]), [LIVING, KITCHEN]);
    // A list with only itself is a player alone, and so is `null`.
    for members in [json!([BEDROOM]), Value::Null] {
        learn(
            &mut groups,
            BEDROOM,
            "idle",
            json!({"group_members": members}),
        );
        assert_eq!(attributes(&mut groups, BEDROOM)["group_members"], json!([]));
    }
}

#[test]
fn a_group_that_only_the_leader_reports_is_the_one_of_all_members() {
    let mut groups = players();
    let given = json!({"group_members": [LIVING, KITCHEN]});
    learn(&mut groups, LIVING, "playing", given);
    let kitchen = attributes(&mut groups, KITCHEN);
    assert_eq!(ids(&kitchen["group_members"]), [LIVING, KITCHEN]);
    assert_eq!(told(groups.unjoin(KITCHEN)), [["unjoin kitchen"]]);
}

#[test]
fn a_permanent_group_lists_its_speakers_only() {
    let mut groups = with_permanent_group();
    let group = attributes(&mut groups, DOWNSTAIRS);
    assert_eq!(ids(&group["group_members"]), [KITCHEN]);
    assert_eq!(group.get("group_volume"), None);
    // Its speaker is not grouped by it, and the group is no candidate.
    let kitchen = attributes(&mut groups, KITCHEN);
    assert_eq!(kitchen["group_members"], json!([]));
    assert_eq!(ids(&kitchen["group_candidates"]), [BEDROOM, LIVING]);
}

#[test]
fn a_group_that_cannot_be_changed_has_members_and_no_feature() {
    let mut groups = players();
    let given = json!({"group_members": [OFFICE, "media_player.x"], "supported_features": 4});
    learn(&mut groups, OFFICE, "playing", given);
    let office = attributes(&mut groups, OFFICE);
    let expected =
        json!([{"entity_id": OFFICE, "name": "office"}, {"entity_id": "media_player.x"}]);
    assert_eq!(office, json!({"group_members": expected}));
    assert_eq!(groups.features(OFFICE), []);
    let refused = groups.join(OFFICE, &[]);
    assert!(matches!(refused, Err(CommandError::NotImplemented(_))));
}

#[test]
fn a_player_without_groups_gets_no_attribute() {
    let mut groups = players();
    let id = "media_player.tv";
    groups.learn(&state(id, "on", json!({"supported_features": 4})));
    assert_eq!(attributes(&mut groups, id), json!({}));
}

#[test]
fn an_unavailable_player_keeps_its_group() {
    let mut groups = grouped(0.4, 0.2);
    learn(&mut groups, KITCHEN, "unavailable", json!({}));
    let kitchen = attributes(&mut groups, KITCHEN);
    assert_eq!(ids(&kitchen["group_members"]), [LIVING, KITCHEN]);
    // Nobody can add it now, and its volume does not count.
    let bedroom = attributes(&mut groups, BEDROOM);
    assert_eq!(ids(&bedroom["group_candidates"]), [LIVING]);
}

#[test]
fn the_candidates_are_the_players_of_the_same_integration() {
    let mut groups = players();
    let living = attributes(&mut groups, LIVING);
    assert_eq!(ids(&living["group_candidates"]), [BEDROOM, KITCHEN]);
    assert_eq!(
        attributes(&mut groups, OFFICE)["group_candidates"],
        json!([])
    );

    groups.registry.get_mut(BEDROOM).expect("a value").hidden = true;
    let living = attributes(&mut groups, LIVING);
    assert_eq!(ids(&living["group_candidates"]), [KITCHEN]);

    // Before Home Assistant 2023.3 the integrations are not known.
    groups.registry.clear();
    let living = attributes(&mut groups, LIVING);
    assert_eq!(living, json!({"group_members": [], "group_candidates": []}));
    assert_eq!(groups.features(LIVING), [MediaPlayerFeature::Grouping]);
}

#[test]
fn the_features_follow_the_integration() {
    let groups = with_permanent_group();
    use MediaPlayerFeature as F;
    let all = [
        F::Grouping,
        F::GroupVolume,
        F::GroupMute,
        F::TransferPlayback,
    ];
    assert_eq!(groups.features(LIVING), all);
    assert_eq!(
        groups.features(DOWNSTAIRS),
        [F::Grouping, F::TransferPlayback]
    );
    assert_eq!(groups.features(OFFICE), [F::Grouping]);
}

#[test]
fn a_change_is_reported_for_every_player_it_concerns_and_once() {
    let mut groups = players();
    for id in [LIVING, KITCHEN, BEDROOM, OFFICE] {
        attributes(&mut groups, id);
    }
    assert!(groups.changes().is_empty());

    let given = json!({"group_members": [LIVING, KITCHEN], "volume_level": 0.4});
    learn(&mut groups, LIVING, "playing", given);
    let changes: BTreeMap<_, _> = groups.changes().into_iter().collect();
    let changed: Vec<&String> = changes.keys().collect();
    // The leader reports it for the kitchen as well. Nothing of it is for the bedroom.
    assert_eq!(changed, [KITCHEN, LIVING]);
    let kitchen = sent(changes[KITCHEN].clone());
    assert_eq!(ids(&kitchen["group_members"]), [LIVING, KITCHEN]);
    assert_eq!(kitchen["group_volume"], 40);
    assert_eq!(kitchen.get("group_candidates"), None);
    assert!(groups.changes().is_empty());

    // Another title is no change of the group.
    let given =
        json!({"group_members": [LIVING, KITCHEN], "volume_level": 0.4, "media_title": "x"});
    learn(&mut groups, LIVING, "playing", given);
    assert!(groups.changes().is_empty());
}

#[test]
fn players_are_added_at_the_leader() {
    let groups = grouped(0.4, 0.2);
    for target in [LIVING, KITCHEN] {
        let steps = groups.join(target, &list(&[BEDROOM, KITCHEN]));
        assert_eq!(told(steps), [["join living_room [bedroom]"]], "{target}");
    }
    let steps = groups.join(BEDROOM, &list(&[LIVING]));
    assert_eq!(told(steps), [["join bedroom [living_room]"]]);
    assert!(told(groups.join(LIVING, &list(&[KITCHEN]))).is_empty());

    let groups = with_permanent_group();
    let steps = groups.join(DOWNSTAIRS, &list(&[BEDROOM]));
    assert_eq!(told(steps), [["join downstairs [bedroom]"]]);
}

#[test]
fn a_player_that_is_not_known_or_does_not_fit_is_refused() {
    let groups = grouped(0.4, 0.2);
    let unknown = list(&["media_player.gone"]);
    let other = list(&[OFFICE]);
    for command in [Groups::join, Groups::remove, Groups::set] {
        let refused = command(&groups, LIVING, &unknown);
        assert!(
            matches!(refused, Err(CommandError::NotFound(_))),
            "{refused:?}"
        );
        let refused = command(&groups, LIVING, &other);
        assert!(
            matches!(refused, Err(CommandError::BadRequest(_))),
            "{refused:?}"
        );
    }
}

#[test]
fn players_are_removed_from_this_group_only() {
    let mut groups = grouped(0.4, 0.2);
    assert_eq!(told(groups.unjoin(KITCHEN)), [["unjoin kitchen"]]);
    assert!(told(groups.unjoin(BEDROOM)).is_empty());
    assert!(told(groups.remove(LIVING, &list(&[BEDROOM]))).is_empty());
    let steps = groups.remove(KITCHEN, &list(&[LIVING, KITCHEN]));
    assert_eq!(told(steps), [["unjoin kitchen"], ["unjoin living_room"]]);

    let mut permanent = with_permanent_group();
    assert_eq!(told(permanent.unjoin(DOWNSTAIRS)), [["unjoin downstairs"]]);
    let steps = permanent.remove(DOWNSTAIRS, &list(&[KITCHEN]));
    assert_eq!(told(steps), [["unjoin kitchen"]]);
    // Without its speakers it is still a group.
    let empty = json!({"group_members": [], "mass_player_type": "group"});
    learn(&mut permanent, DOWNSTAIRS, "idle", empty);
    assert_eq!(told(permanent.unjoin(DOWNSTAIRS)), [["unjoin downstairs"]]);
    learn(&mut groups, KITCHEN, "idle", json!({"group_members": []}));
}

#[test]
fn an_exact_group_adds_before_it_removes() {
    let groups = grouped(0.4, 0.2);
    let steps = groups.set(LIVING, &list(&[BEDROOM]));
    assert_eq!(
        told(steps),
        [["join living_room [bedroom]"], ["unjoin kitchen"]]
    );
    assert!(told(groups.set(LIVING, &list(&[KITCHEN]))).is_empty());
    // The leader is not wanted: it goes last.
    let steps = groups.set(KITCHEN, &list(&[BEDROOM]));
    assert_eq!(
        told(steps),
        [["join living_room [bedroom]"], ["unjoin living_room"]]
    );

    let groups = with_permanent_group();
    let steps = groups.set(DOWNSTAIRS, &list(&[BEDROOM]));
    assert_eq!(
        told(steps),
        [["join downstairs [bedroom]"], ["unjoin kitchen"]]
    );
}

#[test]
fn a_player_plays_alone() {
    let mut groups = players();
    for id in [LIVING, KITCHEN, BEDROOM] {
        let given = json!({"group_members": [LIVING, KITCHEN, BEDROOM]});
        learn(&mut groups, id, "playing", given);
    }
    // The leader keeps its playback, a follower leaves the others together.
    let steps = groups.set(LIVING, &[]);
    assert_eq!(told(steps), [["unjoin kitchen", "unjoin bedroom"]]);
    assert_eq!(told(groups.set(KITCHEN, &[])), [["unjoin kitchen"]]);
    assert_eq!(
        told(groups.set(KITCHEN, &list(&[KITCHEN]))),
        [["unjoin kitchen"]]
    );
    assert!(told(players().set(LIVING, &[])).is_empty());
}

#[test]
fn the_group_volume_is_the_loudest_of_those_that_are_on() {
    let mut groups = grouped(0.4, 0.2);
    for id in [LIVING, KITCHEN] {
        assert_eq!(attributes(&mut groups, id)["group_volume"], 40, "{id}");
    }
    let off = json!({"group_members": [LIVING, KITCHEN], "volume_level": 0.4});
    learn(&mut groups, LIVING, "off", off);
    assert_eq!(attributes(&mut groups, KITCHEN)["group_volume"], 20);
    // A player alone has its own, and one of another integration none.
    learn(&mut groups, BEDROOM, "idle", json!({"volume_level": 0.3}));
    assert_eq!(attributes(&mut groups, BEDROOM)["group_volume"], 30);
    learn(&mut groups, OFFICE, "idle", json!({"volume_level": 0.3}));
    assert_eq!(attributes(&mut groups, OFFICE).get("group_volume"), None);
}

/// The volumes the calls set, the living room first.
fn set(calls: &[Call]) -> Vec<(&str, f64)> {
    let mut set: Vec<_> = calls
        .iter()
        .map(|call| {
            assert_eq!(call.service, "volume_set");
            let level = call.data["volume_level"].as_f64().expect("a level");
            (call.entity_id.as_str(), (level * 100.0).round())
        })
        .collect();
    set.sort_by_key(|(id, _)| *id != LIVING);
    set
}

/// Changes the volume, whose calls are answered at once.
fn change(groups: &mut Groups, level: Level, now: Instant) -> (f64, f64) {
    let leader = groups.change_volume(KITCHEN, level, now).expect("a volume");
    let leader = leader.expect("nothing is on its way");
    let calls = groups.volume_calls(&leader);
    assert!(!groups.volume_sent(&leader, now));
    let set = set(&calls);
    (set[0].1, set[1].1)
}

#[test]
fn a_change_keeps_the_balance() {
    let now = Instant::now();
    assert_eq!(
        change(&mut grouped(0.4, 0.2), Level::Set(20), now),
        (20.0, 10.0)
    );
    assert_eq!(
        change(&mut grouped(0.4, 0.2), Level::Set(70), now),
        (70.0, 60.0)
    );
    assert_eq!(
        change(&mut grouped(0.4, 0.2), Level::Set(100), now),
        (100.0, 100.0)
    );
    assert_eq!(
        change(&mut grouped(0.0, 0.0), Level::Set(30), now),
        (30.0, 30.0)
    );
    assert_eq!(
        change(&mut grouped(1.0, 0.5), Level::Set(100), now),
        (100.0, 50.0)
    );
}

#[test]
fn the_balance_comes_back_from_both_ends() {
    let mut now = Instant::now();
    let mut groups = grouped(0.08, 0.04);
    for (level, expected) in [
        (4, (4.0, 2.0)),
        (8, (8.0, 4.0)),
        (0, (0.0, 0.0)),
        (100, (100.0, 100.0)),
        (8, (8.0, 4.0)),
    ] {
        assert_eq!(change(&mut groups, Level::Set(level), now), expected);
        // The players report it, and time passes.
        volumes(&mut groups, expected.0 / 100.0, expected.1 / 100.0);
        now += SETTLE * 5;
    }
}

#[test]
fn a_member_that_is_changed_by_itself_is_a_new_balance() {
    let now = Instant::now();
    let mut groups = grouped(0.4, 0.2);
    change(&mut groups, Level::Set(20), now);
    // Late: it is still the level before. The next change counts from the reference.
    assert_eq!(
        change(&mut groups, Level::Set(40), now + SETTLE / 2),
        (40.0, 20.0)
    );
    // Turned at the player itself.
    volumes(&mut groups, 0.4, 0.4);
    let later = now + SETTLE * 5;
    assert_eq!(change(&mut groups, Level::Set(20), later), (20.0, 20.0));
    // Changed by a Remote: at once.
    volumes(&mut groups, 0.2, 0.1);
    groups.forget_volume(KITCHEN);
    assert_eq!(change(&mut groups, Level::Set(10), later), (10.0, 5.0));
}

#[test]
fn a_new_member_is_a_new_balance() {
    let now = Instant::now();
    let mut groups = grouped(0.4, 0.2);
    change(&mut groups, Level::Set(20), now);
    learn(&mut groups, KITCHEN, "off", json!({}));
    let leader = groups
        .change_volume(LIVING, Level::Set(50), now)
        .expect("a value")
        .expect("a value");
    assert_eq!(set(&groups.volume_calls(&leader)), [(LIVING, 50.0)]);
}

#[test]
fn the_steps_add_up_and_are_finer_at_the_ends() {
    let now = Instant::now();
    let mut groups = grouped(0.4, 0.2);
    assert_eq!(change(&mut groups, Level::Up, now).0, 43.0);
    assert_eq!(change(&mut groups, Level::Up, now).0, 46.0);
    for (from, up, down) in [
        (0.0, 1.0, 0.0),
        (9.0, 10.0, 8.0),
        (10.0, 12.0, 8.0),
        (30.0, 33.0, 27.0),
        (70.0, 73.0, 67.0),
        (71.0, 73.0, 69.0),
        (90.0, 92.0, 88.0),
        (91.0, 92.0, 90.0),
        (100.0, 100.0, 99.0),
    ] {
        let level = from / 100.0;
        assert_eq!(
            change(&mut grouped(level, level), Level::Up, now).0,
            up,
            "{from}"
        );
        assert_eq!(
            change(&mut grouped(level, level), Level::Down, now).0,
            down,
            "{from}"
        );
    }
}

#[test]
fn only_the_newest_level_waits_for_the_calls_on_their_way() {
    let now = Instant::now();
    let mut groups = grouped(0.4, 0.2);
    let first = groups
        .change_volume(LIVING, Level::Set(38), now)
        .expect("a value");
    assert_eq!(first.as_deref(), Some(LIVING));
    assert_eq!(set(&groups.volume_calls(LIVING))[0].1, 38.0);
    for level in [36, 34, 32] {
        let waits = groups.change_volume(KITCHEN, Level::Set(level), now);
        assert_eq!(waits, Ok(None));
    }
    assert!(groups.volume_sent(LIVING, now));
    assert_eq!(set(&groups.volume_calls(LIVING))[0].1, 32.0);
    assert!(!groups.volume_sent(LIVING, now));
    let next = groups
        .change_volume(LIVING, Level::Set(30), now)
        .expect("a value");
    assert_eq!(next.as_deref(), Some(LIVING));
}

#[test]
fn a_member_without_a_level_is_stepped() {
    let now = Instant::now();
    let mut groups = grouped(0.4, 0.2);
    learn(&mut groups, KITCHEN, "playing", json!({}));
    assert_eq!(attributes(&mut groups, KITCHEN)["group_volume"], 40);
    groups
        .change_volume(LIVING, Level::Down, now)
        .expect("a volume");
    let calls = groups.volume_calls(LIVING);
    let calls: Vec<_> = calls
        .iter()
        .map(|c| (c.service, c.entity_id.as_str()))
        .collect();
    assert_eq!(calls, [("volume_set", LIVING), ("volume_down", KITCHEN)]);

    // None has a level: there is nothing to set.
    let mut groups = grouped(0.4, 0.2);
    for id in [LIVING, KITCHEN] {
        learn(&mut groups, id, "playing", json!({}));
    }
    assert_eq!(attributes(&mut groups, KITCHEN).get("group_volume"), None);
    let refused = groups.change_volume(LIVING, Level::Set(10), now);
    assert!(matches!(refused, Err(CommandError::BadRequest(_))));
    groups.change_volume(LIVING, Level::Up, now).expect("steps");
    let calls = groups.volume_calls(LIVING);
    assert_eq!(calls.iter().filter(|c| c.service == "volume_up").count(), 2);
    assert_eq!(calls.len(), 2);
}

#[test]
fn the_group_is_muted_as_a_whole() {
    let mut groups = players();
    let mute = |groups: &mut Groups, living: bool, kitchen: bool| {
        for (id, muted) in [(LIVING, living), (KITCHEN, kitchen)] {
            let given = json!({"group_members": [LIVING, KITCHEN], "is_volume_muted": muted});
            learn(groups, id, "playing", given);
        }
    };
    let muted = |steps: Result<Steps, CommandError>| -> Vec<Value> {
        let calls = steps.expect("steps").into_iter().flatten();
        calls
            .map(|call| call.data["is_volume_muted"].clone())
            .collect()
    };
    mute(&mut groups, false, true);
    assert_eq!(attributes(&mut groups, LIVING)["group_muted"], false);
    assert_eq!(muted(groups.mute(LIVING, None)), [true, true]);
    mute(&mut groups, true, true);
    assert_eq!(attributes(&mut groups, LIVING)["group_muted"], true);
    assert_eq!(muted(groups.mute(LIVING, None)), [false, false]);
    assert_eq!(muted(groups.mute(LIVING, Some(true))), [true, true]);

    // One of them cannot.
    let given = json!({"group_members": [LIVING, KITCHEN], "supported_features": GROUPING});
    learn(&mut groups, KITCHEN, "playing", given.clone());
    assert_eq!(attributes(&mut groups, LIVING)["group_muted"], true);
    assert_eq!(muted(groups.mute(LIVING, None)), [false]);
    learn(&mut groups, LIVING, "playing", given);
    assert_eq!(attributes(&mut groups, LIVING).get("group_muted"), None);
    let refused = groups.mute(LIVING, None);
    assert!(matches!(refused, Err(CommandError::BadRequest(_))));
}

#[test]
fn the_volume_of_a_group_is_for_music_assistant() {
    let mut groups = with_permanent_group();
    let now = Instant::now();
    for id in [OFFICE, DOWNSTAIRS] {
        let volume = groups.change_volume(id, Level::Up, now);
        assert!(matches!(volume, Err(CommandError::NotImplemented(_))));
        let mute = groups.mute(id, None);
        assert!(matches!(mute, Err(CommandError::NotImplemented(_))));
    }
    let transfer = groups.transfer(OFFICE, None);
    assert!(matches!(transfer, Err(CommandError::NotImplemented(_))));
}

/// The living room plays and leads the kitchen.
fn playing() -> Groups {
    let mut groups = players();
    for id in [LIVING, KITCHEN] {
        let given = json!({"group_members": [LIVING, KITCHEN], "active_queue": "living"});
        learn(&mut groups, id, "playing", given);
    }
    groups
}

#[test]
fn the_sources_have_a_playback_of_their_own() {
    let mut groups = playing();
    // Not the kitchen, which follows. But the kitchen can take over from its leader.
    for id in [BEDROOM, KITCHEN] {
        let sources = attributes(&mut groups, id)["transfer_sources"].clone();
        assert_eq!(ids(&sources), [LIVING], "{id}");
    }
    assert_eq!(
        attributes(&mut groups, LIVING)["transfer_sources"],
        json!([])
    );
    assert_eq!(
        attributes(&mut groups, OFFICE).get("transfer_sources"),
        None
    );
    for (state, queue, offered) in [
        ("paused", json!("bedroom"), true),
        ("buffering", json!("bedroom"), true),
        ("idle", json!("bedroom"), false),
        ("playing", Value::Null, false),
    ] {
        learn(&mut groups, BEDROOM, state, json!({"active_queue": queue}));
        let sources = attributes(&mut groups, LIVING)["transfer_sources"].clone();
        assert_eq!(ids(&sources) == [BEDROOM], offered, "{state}");
    }
}

#[test]
fn a_permanent_group_is_the_source_and_not_its_speaker() {
    let mut groups = with_permanent_group();
    let given = json!({"group_members": [KITCHEN], "active_queue": "downstairs"});
    learn(&mut groups, DOWNSTAIRS, "playing", given);
    learn(
        &mut groups,
        KITCHEN,
        "playing",
        json!({"active_queue": "downstairs"}),
    );
    let sources = attributes(&mut groups, BEDROOM)["transfer_sources"].clone();
    assert_eq!(ids(&sources), [DOWNSTAIRS]);
}

#[test]
fn a_playback_moves_from_the_source_or_from_one_that_plays() {
    let mut groups = playing();
    let from_living = [["transfer_queue bedroom from living_room"]];
    assert_eq!(told(groups.transfer(BEDROOM, Some(LIVING))), from_living);
    assert_eq!(told(groups.transfer(BEDROOM, None)), from_living);
    // A follower stands for its leader.
    assert_eq!(told(groups.transfer(BEDROOM, Some(KITCHEN))), from_living);
    assert!(told(groups.transfer(LIVING, Some(KITCHEN))).is_empty());
    let steps = groups.transfer(KITCHEN, Some(LIVING));
    assert_eq!(told(steps), [["transfer_queue kitchen from living_room"]]);
    // An idle player is no source that is offered, but one that can be given.
    let steps = groups.transfer(LIVING, Some(BEDROOM));
    assert_eq!(told(steps), [["transfer_queue living_room from bedroom"]]);

    for (target, source, code) in [
        (LIVING, None, 400),
        (LIVING, Some(LIVING), 400),
        (LIVING, Some(OFFICE), 400),
        (LIVING, Some("media_player.gone"), 404),
    ] {
        let refused = groups.transfer(target, source).expect_err("refused");
        assert_eq!(refused.status(), code, "{source:?}");
    }
    // One that is paused is not taken by itself.
    learn(
        &mut groups,
        BEDROOM,
        "paused",
        json!({"active_queue": "bedroom"}),
    );
    assert_eq!(
        groups.transfer(LIVING, None).expect_err("refused").status(),
        400
    );
}

#[test]
fn the_players_to_follow_are_the_others_of_the_same_integrations() {
    let mut groups = players();
    assert_eq!(groups.others(&list(&[LIVING])), [BEDROOM, KITCHEN]);
    assert_eq!(groups.others(&list(&[LIVING, OFFICE, KITCHEN])), [BEDROOM]);
    assert!(groups.others(&[]).is_empty());
    assert!(groups.others(&list(&["switch.x"])).is_empty());
    // It cannot be grouped, but can take over a playback.
    learn(
        &mut groups,
        LIVING,
        "idle",
        json!({"supported_features": 4}),
    );
    assert_eq!(groups.others(&list(&[LIVING])), [BEDROOM, KITCHEN]);
    learn(
        &mut groups,
        OFFICE,
        "idle",
        json!({"supported_features": 4}),
    );
    groups
        .registry
        .insert("media_player.x".into(), registered("heos"));
    assert!(groups.others(&list(&[OFFICE])).is_empty());
}

#[test]
fn a_player_that_is_gone_is_forgotten() {
    let mut groups = players();
    attributes(&mut groups, LIVING);
    attributes(&mut groups, BEDROOM);
    groups.retain(|id| id != BEDROOM);
    let changes = groups.changes();
    assert_eq!(changes.len(), 1);
    let candidates = sent(changes[0].1.clone())["group_candidates"].clone();
    assert_eq!(ids(&candidates), [KITCHEN]);
}

#[test]
fn a_player_that_is_not_in_the_registry_any_more_is_forgotten() {
    let mut groups = players();
    let tv = "media_player.tv";
    learn(&mut groups, tv, "idle", json!({}));
    // Only the leader reports the group.
    let given = json!({"group_members": [KITCHEN, LIVING]});
    learn(&mut groups, KITCHEN, "playing", given);
    let living = attributes(&mut groups, LIVING);
    assert_eq!(ids(&living["group_members"]), [KITCHEN, LIVING]);

    let mut registry = groups.registry.clone();
    registry.remove(KITCHEN);
    registry.insert(BEDROOM.to_owned(), registered("heos"));
    groups.set_registry(registry);
    let changes = groups.changes();
    assert_eq!(changes.len(), 1);
    let living = sent(changes[0].1.clone());
    assert_eq!(living["group_members"], json!([]));
    assert_eq!(living["group_candidates"], json!([]));
    // A player whose entry has changed is not gone, and neither is one that never had an entry.
    let known: Vec<&str> = groups.players.keys().map(String::as_str).collect();
    assert_eq!(known, [BEDROOM, LIVING, OFFICE, tv]);
}
