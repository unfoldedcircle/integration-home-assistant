// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Browsing and searching media.

use fake_ha::{FakeHa, MediaItem};
use serde_json::{Value, json};

use crate::client::{Client, error};

const BROWSE: &str = "media_player/browse_media";
const SEARCH: &str = "media_player/search_media";
const SEARCH_SOURCES: &str = "media_source/search_media";
const PLAYER: &str = "media_player.hall";

fn song() -> MediaItem {
    MediaItem::new("Song", "track", "music", "song/1")
        .playable()
        .thumbnail("/song.png")
}

fn song_json() -> Value {
    json!({
        "title": "Song",
        "media_class": "track",
        "media_content_type": "music",
        "media_content_id": "song/1",
        "children_media_class": null,
        "can_play": true,
        "can_expand": false,
        "can_search": false,
        "search_media_classes": null,
        "thumbnail": "/song.png",
    })
}

fn with(mut item: Value, members: &[(&str, Value)]) -> Value {
    for (name, value) in members {
        item[*name] = value.clone();
    }
    item
}

async fn home() -> FakeHa {
    let ha = FakeHa::start().await;
    ha.set_state(PLAYER, "idle", json!({}));
    ha.set_state("media_player.simple", "idle", json!({}));
    let album = MediaItem::new("Album", "album", "album", "album/1").children(vec![song()]);
    let root = MediaItem::new("Library", "directory", "library", "")
        .searchable()
        .children(vec![album, song()]);
    ha.set_media(PLAYER, root);
    ha
}

#[tokio::test]
async fn a_player_is_browsed_level_by_level() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let album = json!({
        "title": "Album",
        "media_class": "album",
        "media_content_type": "album",
        "media_content_id": "album/1",
        "children_media_class": "track",
        "can_play": false,
        "can_expand": true,
        "can_search": false,
        "search_media_classes": null,
        "thumbnail": null,
    });

    let root = client.request(BROWSE, json!({"entity_id": PLAYER})).await;
    assert_eq!(
        root,
        json!({
            "title": "Library",
            "media_class": "directory",
            "media_content_type": "library",
            "media_content_id": "",
            "children_media_class": "directory",
            "can_play": false,
            "can_expand": true,
            "can_search": true,
            "search_media_classes": null,
            "thumbnail": null,
            "not_shown": 0,
            "children": [album, song_json()],
        })
    );

    let item = json!({
        "entity_id": PLAYER,
        "media_content_type": "album",
        "media_content_id": "album/1",
    });
    let item = client.request(BROWSE, item).await;
    let children = [("not_shown", json!(0)), ("children", json!([song_json()]))];
    assert_eq!(item, with(album, &children));

    ha.set_media(
        PLAYER,
        MediaItem::new("Library", "directory", "library", "").expandable(),
    );
    let empty = client.request(BROWSE, json!({"entity_id": PLAYER})).await;
    assert_eq!(empty["can_expand"], true);
    assert_eq!(empty["children"], json!([]));
}

#[tokio::test]
async fn a_search_finds_what_the_test_has_set() {
    let ha = home().await;
    let mut client = Client::connect(&ha).await;
    let query = json!({"entity_id": PLAYER, "search_query": "so"});
    ha.set_found(PLAYER, Vec::new());
    let nothing = client.request(SEARCH, query.clone()).await;
    assert_eq!(nothing, json!({"result": []}));

    ha.set_found(PLAYER, vec![song()]);
    ha.set_found_in_sources(vec![song()]);
    let children = [("not_shown", json!(0)), ("children", json!([]))];
    let found = json!({"result": [with(song_json(), &children)]});
    assert_eq!(client.request(SEARCH, query).await, found);
    let query = json!({
        "search_query": "so",
        "media_content_id": "media-source://radio",
        "media_filter_classes": ["music"],
    });
    assert_eq!(client.request(SEARCH_SOURCES, query).await, found);
}

#[tokio::test]
async fn each_problem_has_its_error() {
    let ha = home().await;
    ha.set_state("light.kitchen", "on", json!({}));
    ha.set_found(PLAYER, Vec::new());
    ha.set_found_in_sources(Vec::new());
    let mut client = Client::connect(&ha).await;
    for (kind, members, expected) in [
        (
            BROWSE,
            json!({"entity_id": "light.kitchen"}),
            error("entity_not_found", "Entity not found"),
        ),
        (
            BROWSE,
            json!({"entity_id": "media_player.gone"}),
            error("entity_not_found", "Entity not found"),
        ),
        (
            BROWSE,
            json!({"entity_id": "media_player.simple"}),
            error("not_supported", "Player does not support browsing media"),
        ),
        (
            SEARCH,
            json!({"entity_id": "media_player.simple", "search_query": "a"}),
            error("not_supported", "Player does not support searching media"),
        ),
        (
            BROWSE,
            json!({"entity_id": PLAYER, "media_content_id": "x", "media_content_type": ""}),
            error("unknown_error", "Media not found: x"),
        ),
        (
            BROWSE,
            json!({"entity_id": PLAYER, "media_content_id": "x"}),
            error(
                "invalid_format",
                "media_content_type and media_content_id must be provided together",
            ),
        ),
        (
            SEARCH_SOURCES,
            json!({"search_query": "a"}),
            error(
                "search_media_failed",
                "Search is not supported for media with content ID ",
            ),
        ),
    ] {
        assert_eq!(client.refused(kind, members).await, expected);
    }

    // The media sources take only a list of classes, a player also a single one.
    let source = "media-source://radio";
    for (kind, members) in [
        (
            SEARCH,
            json!({"entity_id": PLAYER, "search_query": "a", "media_filter_classes": "nonsense"}),
        ),
        (
            SEARCH_SOURCES,
            json!({"media_content_id": source, "search_query": "a", "media_filter_classes": "music"}),
        ),
    ] {
        let (code, _) = client.refused(kind, members).await;
        assert_eq!(code, "invalid_format");
    }
}
