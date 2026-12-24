// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Browsing and searching the media of a player.
//!
//! The driver has no media of its own: it asks Home Assistant, which gives a whole list, and takes the
//! page out of it that the Remote wants. The SDK calls the browser in a task of its own, so a list can
//! take its time.

use std::time::Duration;

use ha_client::{Fields, RequestError};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tracing::warn;
use ucr_integration::entity::CommandError;
use ucr_integration::media::{
    BrowseRequest, BrowseResult, MediaBrowser, MediaItem, Paging, SearchRequest, SearchResult,
};
use url::Url;

use super::media_player::{Handler, NoText};

/// How long Home Assistant may take, as long as the SDK waits. A source of media can hang.
const LIMIT: Duration = Duration::from_secs(10);

/// The most characters of a media identifier of the Integration API.
pub(super) const MAX_ID: usize = 2048;
/// The most characters of a title, a class and a type.
const MAX_TEXT: usize = 255;
/// The most characters of a thumbnail.
const MAX_THUMBNAIL: usize = 32_768;

/// The start of the identifiers of the media sources of Home Assistant, such as its own media files.
const MEDIA_SOURCE: &str = "media-source://";

/// Media sources without music.
const LEFT_OUT: [&str; 7] = [
    "media-source://camera",
    "media-source://image",
    "media-source://image_upload",
    // The photos of a Synology
    "media-source://synology_dsm",
    "media-source://tts",
    // Generated images
    "media-source://ai_task",
    "media-source://shelly",
];

/// The address of the Home Assistant server for images.
pub(super) fn server(address: &Url) -> String {
    let scheme = match address.scheme() {
        "wss" => "https",
        _ => "http",
    };
    let host = address.host_str().unwrap_or_default();
    let port = address.port_or_known_default().unwrap_or_default();
    format!("{scheme}://{host}:{port}")
}

/// The address at which a Remote can load an image. `None` if it is neither an address nor a path of
/// Home Assistant.
pub(super) fn image_address(server: &str, image: &str) -> Option<String> {
    if image.starts_with("http") {
        Some(image.to_owned())
    } else if image.starts_with('/') {
        Some(format!("{server}{image}"))
    } else {
        None
    }
}

/// A message for Home Assistant: its type and its members.
type Request = (&'static str, Fields);

/// The members that name an item. For the top level there are none. Otherwise Home Assistant takes them
/// only together: an empty text for a missing one is a regular value there. A Remote leaves out the type
/// of an item that has an empty one.
fn item(media_id: Option<String>, media_type: Option<String>) -> Fields {
    if media_id.is_none() && media_type.is_none() {
        return Fields::new();
    }
    Fields::from_iter([
        (
            "media_content_id".to_owned(),
            media_id.unwrap_or_default().into(),
        ),
        (
            "media_content_type".to_owned(),
            media_type.unwrap_or_default().into(),
        ),
    ])
}

/// An item of a media source is browsed through the player as well: only the player leaves out what it
/// cannot play.
fn browse(entity_id: &str, request: BrowseRequest) -> Request {
    let mut fields = item(request.media_id, request.media_type);
    fields.insert("entity_id".to_owned(), entity_id.into());
    ("media_player/browse_media", fields)
}

fn search(entity_id: &str, request: SearchRequest) -> Request {
    let is_source = |id: &str| id.starts_with(MEDIA_SOURCE);
    let in_source = request.media_id.as_deref().is_some_and(is_source);
    let mut fields = item(request.media_id, request.media_type);
    fields.insert("search_query".to_owned(), request.query.into());
    if !request.media_classes.is_empty() {
        let classes = request.media_classes.into();
        fields.insert("media_filter_classes".to_owned(), classes);
    }
    if in_source {
        // Home Assistant searches a media source only with a request of its own, without a player.
        fields.remove("media_content_type");
        ("media_source/search_media", fields)
    } else {
        fields.insert("entity_id".to_owned(), entity_id.into());
        ("media_player/search_media", fields)
    }
}

/// A text of an item. Home Assistant does not check what an integration sets, so a number can come
/// instead of one.
#[derive(Debug, Deserialize)]
#[serde(from = "Given")]
struct Text {
    text: String,
    is_number: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Given {
    Text(String),
    Number(serde_json::Number),
}

impl From<Given> for Text {
    fn from(given: Given) -> Self {
        let (text, is_number) = match given {
            Given::Text(text) => (text, false),
            Given::Number(number) => (number.to_string(), true),
        };
        Self { text, is_number }
    }
}

/// An item as Home Assistant gives it.
#[derive(Debug, Deserialize)]
struct HaItem {
    /// Some integrations give none.
    title: Option<Text>,
    media_class: Option<Text>,
    media_content_type: Option<Text>,
    media_content_id: Text,
    #[serde(default, deserialize_with = "flag")]
    can_play: bool,
    #[serde(default, deserialize_with = "flag")]
    can_expand: bool,
    #[serde(default, deserialize_with = "flag")]
    can_search: bool,
    children: Option<Vec<HaItem>>,
    thumbnail: Option<String>,
}

/// What a search has found.
#[derive(Debug, Deserialize)]
struct HaFound {
    result: Option<Vec<HaItem>>,
}

/// Some integrations give a text or a number, such as an empty text for `can_play`.
fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Flag(bool),
        Number(f64),
        Text(String),
    }
    Ok(match Given::deserialize(deserializer)? {
        Given::Flag(flag) => flag,
        Given::Number(number) => (number - 1.0).abs() < f64::EPSILON,
        Given::Text(text) => matches!(text.to_lowercase().as_str(), "1" | "true"),
    })
}

/// A text the SDK can send: not empty and not too long. The SDK leaves out the others, too, but writes
/// the identifier of the item to the log.
fn sendable(text: Option<String>, max: usize) -> Option<String> {
    text.filter(|text| !text.is_empty() && text.chars().count() <= max)
}

impl HaItem {
    /// Whether it is none of the media sources without music.
    fn is_shown(&self) -> bool {
        !LEFT_OUT.contains(&self.media_content_id.text.as_str())
    }

    fn has_title(&self) -> bool {
        let title = self.title.as_ref();
        title.is_some_and(|title| !title.text.is_empty())
    }

    /// Which of its texts are a number.
    fn numbers(&self) -> impl Iterator<Item = NoText> {
        let texts = [
            ("title of a media item", self.title.as_ref()),
            ("media_class of a media item", self.media_class.as_ref()),
            (
                "media_content_type of a media item",
                self.media_content_type.as_ref(),
            ),
            (
                "media_content_id of a media item",
                Some(&self.media_content_id),
            ),
        ];
        let numbers = texts
            .into_iter()
            .filter(|(_, text)| text.is_some_and(|text| text.is_number));
        numbers.map(|(attribute, _)| NoText {
            attribute,
            kind: "a number",
        })
    }

    /// The item without the items in it.
    fn convert(self, server: &str) -> MediaItem {
        let title = self.title.map(|title| title.text).unwrap_or_default();
        let title: String = title.chars().take(MAX_TEXT).collect();
        let mut item = MediaItem::new(self.media_content_id.text, title);
        if let Some(class) = sendable(self.media_class.map(|class| class.text), MAX_TEXT) {
            item = item.media_class(class);
        }
        let media_type = self.media_content_type.map(|media_type| media_type.text);
        if let Some(media_type) = sendable(media_type, MAX_TEXT) {
            item = item.media_type(media_type);
        }
        // Other forms than an address and a path are passed on, such as an image in the text.
        let thumbnail = self.thumbnail;
        let thumbnail = thumbnail.map(|image| image_address(server, &image).unwrap_or(image));
        if let Some(thumbnail) = sendable(thumbnail, MAX_THUMBNAIL) {
            item = item.thumbnail(thumbnail);
        }
        if self.can_play {
            item = item.playable();
        }
        if self.can_expand {
            item = item.browsable();
        }
        if self.can_search {
            item = item.searchable();
        }
        item
    }
}

/// The page of a list, and how many items all pages have. What is left out does not count.
fn page(items: Vec<HaItem>, server: &str, paging: Paging) -> (Vec<MediaItem>, u32) {
    let mut items: Vec<_> = items.into_iter().filter(HaItem::is_shown).collect();
    let given = items.len();
    items.retain(|item| item.has_title() && item.media_content_id.text.chars().count() <= MAX_ID);
    let total = items.len();
    if total != given {
        let left_out = given - total;
        warn!(
            left_out,
            "media items without a title or with a too long identifier"
        );
    }
    let limit = usize::try_from(paging.limit).unwrap_or(usize::MAX);
    let page = items.into_iter().skip(paging.offset()).take(limit);
    let page = page.map(|item| item.convert(server)).collect();
    (page, u32::try_from(total).unwrap_or(u32::MAX))
}

/// Reads an answer of Home Assistant. What is wrong with it is not told: it would have a value of it.
fn read<'de, T: Deserialize<'de>>(answer: Value) -> Result<T, CommandError> {
    T::deserialize(answer).map_err(|_| {
        warn!("Home Assistant has sent media that cannot be read");
        CommandError::Failed("Home Assistant has sent media that cannot be read".into())
    })
}

fn browsed(mut root: HaItem, entity_id: &str, server: &str, paging: Paging) -> BrowseResult {
    let (items, total) = page(root.children.take().unwrap_or_default(), server, paging);
    if !root.has_title() {
        // The SDK sends no item without one.
        let id = Some(&root.media_content_id.text).filter(|id| !id.is_empty());
        let title = id.map_or(entity_id, String::as_str).to_owned();
        root.title = Some(Given::Text(title).into());
    }
    let mut root = root.convert(server);
    if !items.is_empty() {
        root = root.items(items);
    }
    BrowseResult::new(root).total(total)
}

fn found(found: HaFound, server: &str, paging: Paging) -> SearchResult {
    let (items, total) = page(found.result.unwrap_or_default(), server, paging);
    SearchResult::new(items).total(total)
}

/// The answer for a request that has no result.
fn failure(error: RequestError) -> CommandError {
    let (code, message) = match error {
        RequestError::Failed { code, message } => (code, message),
        RequestError::Timeout => return CommandError::Timeout,
        RequestError::NotReady | RequestError::Busy => {
            return CommandError::ServiceUnavailable(error.to_string());
        }
        RequestError::ConnectionEnded => return CommandError::Failed(error.to_string()),
    };
    let text = message.to_lowercase();
    match code.as_str() {
        "entity_not_found" => CommandError::NotFound(message),
        "invalid_format" | "service_validation_error" => CommandError::BadRequest(message),
        "not_supported" => CommandError::ServiceUnavailable(message),
        // The code does not tell these.
        "unknown_error" if text.contains("media not found") || text.contains("invalid path") => {
            CommandError::NotFound(message)
        }
        "home_assistant_error" if text.contains("media content type must be one of") => {
            CommandError::BadRequest(message)
        }
        _ => CommandError::Failed(format!("{code}: {message}")),
    }
}

impl Handler {
    async fn ask(&self, (kind, fields): Request) -> Result<Value, CommandError> {
        let client = self.commands.client()?;
        client.request(kind, fields, LIMIT).await.map_err(failure)
    }

    fn warn_of_numbers<'a>(&self, items: impl IntoIterator<Item = &'a HaItem>) {
        let numbers = items.into_iter().flat_map(HaItem::numbers);
        self.commands.warn_of_no_texts(&self.entity_id, numbers);
    }
}

impl MediaBrowser for Handler {
    async fn browse(&self, request: BrowseRequest) -> Result<BrowseResult, CommandError> {
        let paging = request.paging;
        let answer = self.ask(browse(&self.entity_id, request)).await?;
        let root: HaItem = read(answer)?;
        self.warn_of_numbers(root.children.iter().flatten().chain([&root]));
        let server = self.commands.server();
        Ok(browsed(root, &self.entity_id, &server, paging))
    }

    async fn search(&self, request: SearchRequest) -> Result<SearchResult, CommandError> {
        let paging = request.paging;
        let answer = self.ask(search(&self.entity_id, request)).await?;
        let answer: HaFound = read(answer)?;
        self.warn_of_numbers(answer.result.iter().flatten());
        Ok(found(answer, &self.commands.server(), paging))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PLAYER: &str = "media_player.test";
    const SERVER: &str = "http://homeassistant.local:8123";

    fn owned(text: Option<&str>) -> Option<String> {
        text.map(str::to_owned)
    }

    fn browse_message(media_id: Option<&str>, media_type: Option<&str>) -> Value {
        let mut request = BrowseRequest::new();
        (request.media_id, request.media_type) = (owned(media_id), owned(media_type));
        message(browse(PLAYER, request))
    }

    fn search_message(media_id: Option<&str>, media_type: Option<&str>, classes: &[&str]) -> Value {
        let mut request = SearchRequest::new("foo");
        (request.media_id, request.media_type) = (owned(media_id), owned(media_type));
        request.media_classes = classes.iter().map(|class| (*class).to_owned()).collect();
        message(search(PLAYER, request))
    }

    fn message((kind, fields): Request) -> Value {
        let mut message = Value::Object(fields);
        message["type"] = kind.into();
        message
    }

    #[test]
    fn the_top_level_is_asked_for_without_an_id_and_a_type() {
        let expected = json!({"type": "media_player/browse_media", "entity_id": PLAYER});
        assert_eq!(browse_message(None, None), expected);
        let expected = json!({
            "type": "media_player/search_media", "entity_id": PLAYER, "search_query": "foo",
        });
        assert_eq!(search_message(None, None, &[]), expected);
    }

    #[test]
    fn an_item_is_named_by_its_id_and_its_type_together() {
        let service = "speaker://media/1028/service?name=Favorites";
        for (media_id, media_type, expected_id, expected_type) in [
            (Some("42"), Some("album"), "42", "album"),
            (Some(""), Some("favorites"), "", "favorites"),
            (None, Some("favorites"), "", "favorites"),
            (Some(service), None, service, ""),
            (Some("42"), Some(""), "42", ""),
            (Some(""), Some(""), "", ""),
            (Some(""), None, "", ""),
            (None, Some(""), "", ""),
        ] {
            let expected = json!({
                "type": "media_player/browse_media", "entity_id": PLAYER,
                "media_content_id": expected_id, "media_content_type": expected_type,
            });
            assert_eq!(browse_message(media_id, media_type), expected);
            let expected = json!({
                "type": "media_player/search_media", "entity_id": PLAYER, "search_query": "foo",
                "media_content_id": expected_id, "media_content_type": expected_type,
            });
            assert_eq!(search_message(media_id, media_type, &[]), expected);
        }
    }

    #[test]
    fn a_media_source_is_browsed_through_the_player_and_searched_on_its_own() {
        for (media_id, media_type, expected_type) in [
            ("media-source://media_source", Some("app"), "app"),
            // Folders of the own media files have an empty type.
            ("media-source://media_source/local/Music", None, ""),
        ] {
            let expected = json!({
                "type": "media_player/browse_media", "entity_id": PLAYER,
                "media_content_id": media_id, "media_content_type": expected_type,
            });
            assert_eq!(browse_message(Some(media_id), media_type), expected);
        }
        let radio = "media-source://radio_browser";
        for media_type in [Some("app"), Some(""), None] {
            let expected = json!({
                "type": "media_source/search_media", "search_query": "foo",
                "media_content_id": radio, "media_filter_classes": ["music"],
            });
            assert_eq!(
                search_message(Some(radio), media_type, &["music"]),
                expected
            );
        }
    }

    #[test]
    fn a_flag_is_read_leniently() {
        let read = |value: Value| {
            let item = json!({"media_content_id": "1", "can_play": value});
            HaItem::deserialize(item).map(|item| item.can_play)
        };
        for yes in [
            json!(true),
            json!(1),
            json!("1"),
            json!("true"),
            json!("TRUE"),
        ] {
            assert!(read(yes.clone()).expect("a flag"), "{yes}");
        }
        for no in [
            json!(false),
            json!(0),
            json!(42),
            json!(-1),
            json!(1.5),
            json!("0"),
            json!("False"),
            json!("yes"),
            json!(""),
        ] {
            assert!(!read(no.clone()).expect("a flag"), "{no}");
        }
        for none in [Value::Null, json!([]), json!({})] {
            assert!(read(none.clone()).is_err(), "{none}");
        }
        let without = HaItem::deserialize(json!({"media_content_id": "1"})).expect("an item");
        assert!(!without.can_play && !without.can_expand && !without.can_search);
    }

    /// An item with one difference to a plain track.
    fn track(id: &str, key: &str, value: Value) -> Value {
        let mut item = json!({
            "title": id, "media_class": "track", "media_content_type": "music",
            "media_content_id": id, "children_media_class": null, "can_play": true,
            "can_expand": false, "can_search": false, "thumbnail": null,
        });
        item[key] = value;
        item
    }

    fn convert(item: Value) -> Value {
        let item = HaItem::deserialize(item).expect("an item");
        serde_json::to_value(item.convert(SERVER)).expect("JSON")
    }

    #[test]
    fn an_item_of_home_assistant_becomes_a_media_item() {
        let album = json!({
            "title": "Blue Hour", "media_class": "album", "media_content_type": "album",
            "media_content_id": "42", "can_play": true, "can_expand": true, "thumbnail": "/a?b=c",
        });
        let expected = json!({
            "media_id": "42", "title": "Blue Hour", "media_class": "album", "media_type": "album",
            "can_browse": true, "can_play": true, "thumbnail": format!("{SERVER}/a?b=c"),
        });
        assert_eq!(convert(album), expected);
        let least = json!({"media_content_id": ""});
        assert_eq!(convert(least), json!({"media_id": "", "title": ""}));
        let searchable = convert(track("1", "can_search", json!("True")));
        assert_eq!(searchable["can_search"], true);
    }

    #[test]
    fn class_and_type_are_the_names_of_home_assistant() {
        for (key, read) in [
            ("media_class", "media_class"),
            ("media_content_type", "media_type"),
        ] {
            for name in ["tvshow", "tv_show", "favorites", "Album", "spotify://album"] {
                assert_eq!(convert(track("1", key, json!(name)))[read], name);
            }
            for none in [json!(""), Value::Null, json!("x".repeat(256))] {
                assert_eq!(convert(track("1", key, none)).get(read), None);
            }
        }
    }

    #[test]
    fn a_thumbnail_is_completed_only_if_it_is_a_path() {
        let thumbnail = |value: &str| convert(track("1", "thumbnail", json!(value)));
        for (given, expected) in [
            ("https://example.com/1.png", "https://example.com/1.png"),
            (
                "/api/proxy?token=abc",
                "http://homeassistant.local:8123/api/proxy?token=abc",
            ),
            ("data:image/png;base64,AAAA", "data:image/png;base64,AAAA"),
        ] {
            assert_eq!(thumbnail(given)["thumbnail"], expected);
        }
        assert_eq!(thumbnail("").get("thumbnail"), None);
        assert_eq!(thumbnail(&"x".repeat(32_769)).get("thumbnail"), None);
    }

    #[test]
    fn the_address_for_images_has_the_host_and_the_port() {
        for (address, expected) in [
            (
                "ws://ha.example.com:8123/api/websocket",
                "http://ha.example.com:8123",
            ),
            (
                "wss://ha.example.com/api/websocket",
                "https://ha.example.com:443",
            ),
            ("ws://ha.example.com", "http://ha.example.com:80"),
            ("ws://user:secret@[fd00::1]:8123/", "http://[fd00::1]:8123"),
        ] {
            let address = Url::parse(address).expect("an address");
            assert_eq!(server(&address), expected);
        }
    }

    /// The titles of a page, and the count.
    fn titles(items: Vec<Value>, page_number: u32, limit: u32) -> (Vec<String>, u32) {
        let items = Vec::deserialize(Value::from(items)).expect("items");
        let (items, total) = page(items, SERVER, Paging::new(page_number, limit));
        let items = serde_json::to_value(items).expect("JSON");
        let items = items.as_array().expect("a list").iter();
        let titles = items.map(|item| item["title"].as_str().expect("a title").to_owned());
        (titles.collect(), total)
    }

    #[test]
    fn a_page_is_cut_from_what_is_left() {
        let mut items: Vec<_> = (1..=25)
            .map(|n| track(&n.to_string(), "can_play", json!(true)))
            .collect();
        // None of these counts, or moves the pages.
        for (at, id) in LEFT_OUT.iter().enumerate() {
            items.insert(at * 2, track(id, "can_play", json!(true)));
        }
        items.insert(3, track("null", "title", Value::Null));
        items.insert(5, track("empty", "title", json!("")));
        items.insert(8, track(&"x".repeat(2049), "title", json!("Too long")));
        let numbers = |from: u32, to: u32| (from..=to).map(|n| n.to_string()).collect::<Vec<_>>();
        for (page, limit, expected) in [
            (1, 10, numbers(1, 10)),
            (2, 10, numbers(11, 20)),
            (3, 10, numbers(21, 25)),
            (4, 10, Vec::new()),
            (u32::MAX, 100, Vec::new()),
            (1, 100, numbers(1, 25)),
        ] {
            assert_eq!(titles(items.clone(), page, limit), (expected, 25));
        }
        // Only the source itself is left out.
        let folder = "media-source://image/folder";
        let items = vec![track(folder, "can_play", json!(true))];
        assert_eq!(titles(items, 1, 10), (vec![folder.to_owned()], 1));
    }

    #[test]
    fn a_long_title_is_cut() {
        let title = convert(track("1", "title", json!("ü".repeat(300))));
        assert_eq!(title["title"], "ü".repeat(255));
    }

    fn browse_result(answer: Value) -> Result<BrowseResult, CommandError> {
        read(answer).map(|root| browsed(root, PLAYER, SERVER, Paging::default()))
    }

    fn search_result(answer: Value) -> Result<SearchResult, CommandError> {
        read(answer).map(|answer| found(answer, SERVER, Paging::default()))
    }

    #[test]
    fn a_number_instead_of_a_text_is_given_as_text() {
        let item = json!({
            "title": 1984, "media_class": 1, "media_content_type": 2, "media_content_id": 4.5,
        });
        let expected =
            json!({"title": "1984", "media_class": "1", "media_type": "2", "media_id": "4.5"});
        assert_eq!(convert(item.clone()), expected);
        let numbers = |item| {
            let item = HaItem::deserialize(item).expect("an item");
            let numbers = item.numbers();
            numbers.map(|number| number.attribute).collect::<Vec<_>>()
        };
        let expected = [
            "title",
            "media_class",
            "media_content_type",
            "media_content_id",
        ];
        assert_eq!(
            numbers(item),
            expected.map(|name| format!("{name} of a media item"))
        );
        assert!(numbers(track("5", "title", json!("5"))).is_empty());
    }

    #[test]
    fn a_browsed_item_without_a_title_gets_its_id_or_the_one_of_the_player() {
        for (title, id, expected) in [
            (json!("Album"), "42", "Album"),
            (Value::Null, "42", "42"),
            (json!(""), "42", "42"),
            (Value::Null, "", PLAYER),
        ] {
            let answer = json!({"title": title, "media_content_id": id});
            let expected = BrowseResult::new(MediaItem::new(id, expected)).total(0);
            assert_eq!(browse_result(answer), Ok(expected));
        }
    }

    #[test]
    fn an_answer_that_cannot_be_read_is_an_error() {
        let failed = |result: Result<(), CommandError>| {
            assert_eq!(result.expect_err("an error").status(), 500);
        };
        let nameless = json!({"title": "No identifier"});
        for answer in [
            Value::Null,
            json!([]),
            nameless.clone(),
            json!({"media_content_id": "1", "children": [nameless]}),
            json!({"media_content_id": "1", "children": "none"}),
            json!({"media_content_id": null}),
            json!({"media_content_id": "1", "title": true}),
            json!({"media_content_id": ["1"]}),
        ] {
            failed(browse_result(answer).map(drop));
        }
        for answer in [
            Value::Null,
            json!({"result": [nameless]}),
            json!({"result": 5}),
        ] {
            failed(search_result(answer).map(drop));
        }
        for empty in [json!({}), json!({"result": null}), json!({"result": []})] {
            let nothing = SearchResult::new([]).total(0);
            assert_eq!(search_result(empty), Ok(nothing));
        }
    }

    #[test]
    fn an_error_of_home_assistant_has_a_matching_code() {
        for (code, message, expected) in [
            ("entity_not_found", "Entity not found", 404),
            ("invalid_format", "expected str", 400),
            ("service_validation_error", "not valid", 400),
            (
                "not_supported",
                "Player does not support browsing media",
                503,
            ),
            ("unknown_error", "Media not found: playlist 12", 404),
            ("unknown_error", "INVALID PATH", 404),
            ("unknown_error", "Something else", 500),
            (
                "home_assistant_error",
                "Media content type must be one of a, b",
                400,
            ),
            ("home_assistant_error", "Media not found", 500),
            ("timeout", "Media not found", 500),
            ("search_media_failed", "", 500),
            ("", "", 500),
        ] {
            let error = failure(RequestError::Failed {
                code: code.to_owned(),
                message: message.to_owned(),
            });
            assert_eq!(error.status(), expected, "{code} {message}");
            assert!(error.to_string().ends_with(message), "{error}");
        }
        for (error, expected) in [
            (RequestError::Timeout, 408),
            (RequestError::NotReady, 503),
            (RequestError::Busy, 503),
            (RequestError::ConnectionEnded, 500),
        ] {
            assert_eq!(failure(error).status(), expected);
        }
    }
}
