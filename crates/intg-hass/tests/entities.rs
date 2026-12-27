// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What each entity type reports to a Remote, and the services its commands call.

mod common;

use common::{Driver, QUIET, available, event, states, subscribe};
use fake_ha::FakeHa;
use serde_json::{Value, json};
use ucr_integration_testing::TestRemote;

/// A command with the service it calls and its data, or the code of the refusal.
type Case = (&'static str, Value, Result<(&'static str, Value), u16>);

async fn send(remote: &mut TestRemote, kind: &str, id: &str, cmd: &str, params: Value) -> Value {
    let data = json!({"entity_type": kind, "entity_id": id, "cmd_id": cmd, "params": params});
    let answer = remote.request("entity_command", Some(data)).await;
    answer.expect("an answer")["code"].clone()
}

/// The next service call: its service and data.
async fn called(ha: &FakeHa, id: &str) -> (Value, Value) {
    let call = ha.expect_message("call_service").await;
    let domain = id.split_once('.').expect("a domain").0;
    assert_eq!(call["domain"], domain);
    assert_eq!(call["target"], json!({"entity_id": id}));
    (call["service"].clone(), call["service_data"].clone())
}

async fn check(kind: &str, id: &str, state: &str, attributes: Value, cases: Vec<Case>) {
    let ha = FakeHa::start().await;
    ha.set_state(id, state, attributes);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    assert_eq!(available(&mut remote).await[0]["entity_type"], kind);
    let mut calls = 0;
    for (cmd, params, expected) in cases {
        let code = send(&mut remote, kind, id, cmd, params.clone()).await;
        match expected {
            Ok((service, data)) => {
                assert_eq!(code, 200, "{cmd} {params}");
                let call = called(&ha, id).await;
                assert_eq!(call, (service.into(), data), "{cmd} {params}");
                calls += 1;
            }
            Err(expected) => assert_eq!(code, expected, "{cmd} {params}"),
        }
    }
    tokio::time::sleep(QUIET).await;
    assert_eq!(ha.messages("call_service").len(), calls);
}

const NONE: Value = Value::Null;

#[tokio::test]
async fn the_commands_of_a_light() {
    let range = json!({"min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 4000});
    let on = |params: Value, data: Value| ("on", params, Ok(("turn_on", data)));
    let all = json!({"brightness": 1, "hue": 180, "saturation": 200, "color_temperature": 100});
    let all_data = json!({"brightness": 1, "hs_color": [180, 78], "color_temp_kelvin": 2202});
    let cases = vec![
        on(json!({}), json!({})),
        on(json!({"brightness": 140}), json!({"brightness": 140})),
        on(
            json!({"color_temperature": 50}),
            json!({"color_temp_kelvin": 2840}),
        ),
        on(json!({"hue": 180}), json!({})),
        on(all, all_data),
        ("on", json!({"color_temperature": 101}), Err(400)),
        ("on", json!({"brightness": 256}), Err(400)),
        ("off", json!({}), Ok(("turn_off", NONE))),
        ("toggle", json!({}), Ok(("toggle", NONE))),
        ("dim_up", json!({}), Err(501)),
    ];
    check("light", "light.kitchen", "on", range, cases).await;
}

#[tokio::test]
async fn the_commands_of_a_cover() {
    let position = |value: Value| ("position", json!({"position": value}));
    let (half, closed, too_far) = (
        position(json!(50.0)),
        position(json!(0)),
        position(json!(101)),
    );
    let set = |value: u8| Ok(("set_cover_position", json!({"position": value})));
    let cases = vec![
        ("open", json!({}), Ok(("open_cover", NONE))),
        ("close", json!({}), Ok(("close_cover", NONE))),
        ("stop", json!({}), Ok(("stop_cover", NONE))),
        (half.0, half.1, set(50)),
        (closed.0, closed.1, set(0)),
        (too_far.0, too_far.1, Err(400)),
        ("position", json!({}), Err(400)),
        ("tilt_up", json!({}), Err(501)),
    ];
    check("cover", "cover.blind", "open", json!({}), cases).await;
}

#[tokio::test]
async fn the_commands_of_a_climate_device() {
    let mode = |mode: &str| json!({"hvac_mode": mode});
    let set = |mode: &str| Ok(("set_hvac_mode", json!({"hvac_mode": mode})));
    let temperature = |value: Value| json!({"temperature": value});
    let cases = vec![
        ("on", json!({}), Ok(("turn_on", NONE))),
        ("off", json!({}), Ok(("turn_off", NONE))),
        ("hvac_mode", mode("OFF"), set("off")),
        ("hvac_mode", mode("HEAT"), set("heat")),
        ("hvac_mode", mode("COOL"), set("cool")),
        ("hvac_mode", mode("HEAT_COOL"), set("heat_cool")),
        ("hvac_mode", mode("AUTO"), set("auto")),
        ("hvac_mode", mode("FAN"), set("fan_only")),
        // Only heat and cool have a target temperature in the command.
        (
            "hvac_mode",
            json!({"hvac_mode": "OFF", "temperature": 20}),
            set("off"),
        ),
        (
            "hvac_mode",
            json!({"hvac_mode": "AUTO", "temperature": 20}),
            set("auto"),
        ),
        (
            "hvac_mode",
            json!({"hvac_mode": "HEAT", "temperature": "20"}),
            Err(400),
        ),
        ("hvac_mode", mode("DRY"), Err(400)),
        ("hvac_mode", mode("heat"), Err(400)),
        ("hvac_mode", json!({}), Err(400)),
        (
            "target_temperature",
            temperature(json!(22.5)),
            Ok(("set_temperature", temperature(json!(22.5)))),
        ),
        ("target_temperature", temperature(json!("22.5")), Err(400)),
        ("target_temperature", json!({}), Err(400)),
        ("fan_mode", json!({}), Err(501)),
        ("target_temperature_range", json!({}), Err(501)),
    ];
    check("climate", "climate.office", "heat", json!({}), cases).await;
}

#[tokio::test]
async fn the_commands_of_a_select() {
    for id in ["select.input", "input_select.scene"] {
        let option = json!({"option": "B"});
        let cycle = |cycle: bool| json!({"cycle": cycle});
        let cases = vec![
            (
                "select_option",
                option.clone(),
                Ok(("select_option", option)),
            ),
            ("select_option", json!({}), Err(400)),
            ("select_first", json!({}), Ok(("select_first", NONE))),
            ("select_last", json!({}), Ok(("select_last", NONE))),
            ("select_next", json!({}), Ok(("select_next", cycle(true)))),
            (
                "select_next",
                cycle(false),
                Ok(("select_next", cycle(false))),
            ),
            (
                "select_previous",
                cycle(true),
                Ok(("select_previous", cycle(true))),
            ),
            ("toggle", json!({}), Err(501)),
        ];
        check("select", id, "A", json!({"options": ["A", "B"]}), cases).await;
    }
}

#[tokio::test]
async fn a_mode_with_a_temperature_sets_the_mode_first() {
    let ha = FakeHa::start().await;
    ha.set_state("climate.office", "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    for (mode, service_mode) in [("HEAT", "heat"), ("COOL", "cool")] {
        let params = json!({"hvac_mode": mode, "temperature": 21.5});
        let code = send(
            &mut remote,
            "climate",
            "climate.office",
            "hvac_mode",
            params,
        )
        .await;
        assert_eq!(code, 200);
        let expected = (json!("set_hvac_mode"), json!({"hvac_mode": service_mode}));
        assert_eq!(called(&ha, "climate.office").await, expected);
        let expected = (json!("set_temperature"), json!({"temperature": 21.5}));
        assert_eq!(called(&ha, "climate.office").await, expected);
    }
}

/// The ranges of the lights belong to them.
#[tokio::test]
async fn a_removed_light_does_not_change_the_range_of_another() {
    let ha = FakeHa::start().await;
    let range = json!({"min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 4000});
    ha.set_state("light.a", "on", range.clone());
    ha.set_state("light.b", "on", range);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    let kelvin = async |remote: &mut TestRemote| {
        let params = json!({"color_temperature": 50});
        assert_eq!(send(remote, "light", "light.b", "on", params).await, 200);
        called(&ha, "light.b").await.1["color_temp_kelvin"].clone()
    };
    ha.remove_state("light.a");
    // No Remote uses it: that it is gone is read with the list.
    available(&mut remote).await;
    let removed = remote.expect_event("entity_removed").await;
    removed.expect("the light is gone");
    assert_eq!(kelvin(&mut remote).await, 2840);

    // Without a range, the one Home Assistant uses by default.
    subscribe(&mut remote, &["light.b"]).await;
    ha.set_state("light.b", "off", json!({}));
    remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    assert_eq!(kelvin(&mut remote).await, 3063);
}

/// The SDK keeps the last value of an attribute, and gives it to a Remote that missed the change.
#[tokio::test]
async fn after_a_standby_a_remote_gets_the_last_values_as_well() {
    let id = "light.kitchen";
    let ha = FakeHa::start().await;
    let colour = json!({"color_mode": "hs", "hs_color": [120, 75]});
    ha.set_state(id, "on", colour);
    let driver = Driver::start(&ha).await;
    let mut awake = driver.remote().await;
    let mut asleep = driver.remote().await;
    for remote in [&mut awake, &mut asleep] {
        available(remote).await;
        subscribe(remote, &[id]).await;
    }
    event(&mut asleep, "enter_standby").await;
    let white = json!({"color_mode": "color_temp", "color_temp_kelvin": 2702});
    ha.set_state(id, "on", white);
    let change = awake.expect_event("entity_change").await.expect("a change");
    assert_eq!(
        change["msg_data"]["attributes"],
        json!({"color_temperature": 63})
    );
    event(&mut asleep, "exit_standby").await;
    let change = asleep
        .expect_event("entity_change")
        .await
        .expect("a change");
    let expected = json!({"state": "ON", "color_temperature": 63, "hue": 120, "saturation": 191});
    assert_eq!(change["msg_data"]["attributes"], expected);
}

/// The SDK keeps the first handler of an entity: the range must be the one of now.
#[tokio::test]
async fn a_colour_temperature_is_set_in_the_range_the_light_has_now() {
    let id = "light.kitchen";
    let ha = FakeHa::start().await;
    ha.set_state(id, "off", json!({}));
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[id]).await;
    let kelvin = async |remote: &mut TestRemote| {
        let params = json!({"color_temperature": 50});
        assert_eq!(send(remote, "light", id, "on", params).await, 200);
        called(&ha, id).await.1["color_temp_kelvin"].clone()
    };
    assert_eq!(kelvin(&mut remote).await, 3063);

    let range = json!({"min_color_temp_kelvin": 2202, "max_color_temp_kelvin": 4000});
    ha.set_state(id, "on", range);
    remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    assert_eq!(kelvin(&mut remote).await, 2840);

    event(&mut remote, "enter_standby").await;
    ha.expect_end().await;
    let range = json!({"min_color_temp_kelvin": 2000, "max_color_temp_kelvin": 6500});
    ha.set_state(id, "on", range);
    event(&mut remote, "exit_standby").await;
    states(&mut remote).await;
    assert_eq!(kelvin(&mut remote).await, 3059);
}

/// As with the released driver: a Remote keeps the last value, and gets no `null`.
#[tokio::test]
async fn what_home_assistant_no_longer_gives_is_not_reported() {
    let id = "light.kitchen";
    let ha = FakeHa::start().await;
    let on = json!({"brightness": 128, "color_mode": "hs", "hs_color": [120, 75]});
    ha.set_state(id, "on", on);
    let driver = Driver::start(&ha).await;
    let mut remote = driver.remote().await;
    available(&mut remote).await;
    subscribe(&mut remote, &[id]).await;
    let off = json!({"brightness": null, "color_mode": null, "hs_color": null});
    ha.set_state(id, "off", off);
    let change = remote
        .expect_event("entity_change")
        .await
        .expect("a change");
    assert_eq!(change["msg_data"]["attributes"], json!({"state": "OFF"}));
}

#[tokio::test]
async fn the_commands_of_a_remote() {
    let send = |data: Value| Ok(("send_command", data));
    let once = json!({"command": "power_on"});
    let cases = vec![
        ("on", json!({}), Ok(("turn_on", NONE))),
        ("off", json!({}), Ok(("turn_off", NONE))),
        ("toggle", json!({}), Ok(("toggle", NONE))),
        ("send_cmd", once.clone(), send(once.clone())),
        (
            "send_cmd",
            json!({"command": " volume up ", "repeat": 2, "delay": 100, "hold": 1000}),
            send(
                json!({"command": " volume up ", "num_repeats": 2, "delay_secs": 0.1, "hold_secs": 1.0}),
            ),
        ),
        // What Home Assistant does without them. A delay is up to the device.
        (
            "send_cmd",
            json!({"command": "power_on", "repeat": 0, "hold": 0}),
            send(once.clone()),
        ),
        (
            "send_cmd",
            json!({"command": "power_on", "repeat": 1, "delay": 0}),
            send(json!({"command": "power_on", "delay_secs": 0.0})),
        ),
        (
            "send_cmd",
            json!({"command": "a", "repeat": 1000, "delay": 60000, "hold": 60000}),
            send(
                json!({"command": "a", "num_repeats": 100, "delay_secs": 10.0, "hold_secs": 10.0}),
            ),
        ),
        (
            "send_cmd_sequence",
            json!({"sequence": ["a", "b", "a"], "repeat": 3, "delay": 250, "hold": 500}),
            send(
                json!({"command": ["a", "b", "a"], "num_repeats": 3, "delay_secs": 0.25, "hold_secs": 0.5}),
            ),
        ),
        ("send_cmd", json!({}), Err(400)),
        ("send_cmd", json!({"command": " "}), Err(400)),
        ("send_cmd", json!({"command": 123}), Err(400)),
        ("send_cmd", json!({"command": "a", "repeat": -1}), Err(400)),
        ("send_cmd", json!({"command": "a", "hold": "1"}), Err(400)),
        ("send_cmd_sequence", json!({"sequence": "a"}), Err(400)),
        ("send_cmd_sequence", json!({"sequence": []}), Err(400)),
        ("send_cmd_sequence", json!({"sequence": ["a", 1]}), Err(400)),
        ("stop_send", json!({}), Err(501)),
        ("learn", json!({}), Err(501)),
    ];
    check("remote", "remote.office_tv", "on", json!({}), cases).await;
}

#[tokio::test]
async fn the_commands_of_a_media_player() {
    let plain = |cmd, service| (cmd, json!({}), Ok((service, NONE)));
    let play = |params: Value, data: Value| ("play_media", params, Ok(("play_media", data)));
    let volume = |params: Value| ("volume", params, Err(400));
    let mut cases = vec![
        plain("on", "turn_on"),
        plain("off", "turn_off"),
        plain("toggle", "toggle"),
        plain("play_pause", "media_play_pause"),
        plain("stop", "media_stop"),
        plain("previous", "media_previous_track"),
        plain("next", "media_next_track"),
        plain("clear_playlist", "clear_playlist"),
        plain("volume_up", "volume_up"),
        plain("volume_down", "volume_down"),
        (
            "mute",
            json!({}),
            Ok(("volume_mute", json!({"is_volume_muted": true}))),
        ),
        (
            "unmute",
            json!({}),
            Ok(("volume_mute", json!({"is_volume_muted": false}))),
        ),
        (
            "seek",
            json!({"media_position": 90}),
            Ok(("media_seek", json!({"seek_position": 90}))),
        ),
        ("seek", json!({}), Err(400)),
        ("seek", json!({"media_position": -1}), Err(400)),
        ("seek", json!({"media_position": "90"}), Err(400)),
        volume(json!({})),
        volume(json!({"volume": -1})),
        volume(json!({"volume": 101})),
        volume(json!({"volume": 0.5})),
        volume(json!({"volume": true})),
        ("shuffle", json!({}), Err(400)),
        ("shuffle", json!({"shuffle": "on"}), Err(400)),
        ("repeat", json!({}), Err(400)),
        ("repeat", json!({"repeat": "SOME"}), Err(400)),
        (
            "select_source",
            json!({"source": "HDMI 1"}),
            Ok(("select_source", json!({"source": "HDMI 1"}))),
        ),
        ("select_source", json!({}), Err(400)),
        (
            "select_sound_mode",
            json!({"mode": "Stereo"}),
            Ok(("select_sound_mode", json!({"sound_mode": "Stereo"}))),
        ),
        (
            "select_sound_mode",
            json!({"sound_mode": "Stereo"}),
            Err(400),
        ),
        play(
            json!({"media_id": "42", "media_type": "album"}),
            json!({"media_content_id": "42", "media_content_type": "album"}),
        ),
        play(
            json!({"media_id": "42", "media_type": "album", "play_media_action": "PLAY_NEXT"}),
            json!({"media_content_id": "42", "media_content_type": "album"}),
        ),
        ("play_media", json!({}), Err(400)),
        ("play_media", json!({"media_type": "album"}), Err(400)),
    ];
    for (volume, level) in [(0, 0.0), (1, 0.01), (50, 0.5), (100, 1.0)] {
        let data = json!({"volume_level": level});
        cases.push((
            "volume",
            json!({"volume": volume}),
            Ok(("volume_set", data)),
        ));
    }
    for shuffle in [true, false] {
        let data = json!({"shuffle": shuffle});
        cases.push(("shuffle", data.clone(), Ok(("shuffle_set", data))));
    }
    for (mode, service_mode) in [("OFF", "off"), ("ALL", "all"), ("ONE", "one")] {
        let data = json!({"repeat": service_mode});
        cases.push(("repeat", json!({"repeat": mode}), Ok(("repeat_set", data))));
    }
    for (action, enqueue) in [
        ("PLAY_NOW", "play"),
        ("PLAY_NEXT", "next"),
        ("ADD_TO_QUEUE", "add"),
        ("replace", "replace"),
        ("other", "play"),
    ] {
        cases.push(play(
            json!({"media_id": "42", "media_type": "album", "action": action}),
            json!({"media_content_id": "42", "media_content_type": "album", "enqueue": enqueue}),
        ));
    }
    // Home Assistant refuses a call without the type.
    for params in [
        json!({"media_id": "42"}),
        json!({"media_id": "42", "media_type": null}),
        json!({"media_id": "42", "media_type": ""}),
    ] {
        cases.push(play(
            params,
            json!({"media_content_id": "42", "media_content_type": ""}),
        ));
    }
    for other in [
        "fast_forward",
        "rewind",
        "mute_toggle",
        "stop_send",
        "cursor_up",
        "digit_1",
        "home",
        "channel_up",
        "function_red",
        "record",
        "settings",
        "dance",
    ] {
        cases.push((other, json!({}), Err(501)));
    }
    let id = "media_player.living_room";
    check("media_player", id, "playing", json!({}), cases).await;
}
