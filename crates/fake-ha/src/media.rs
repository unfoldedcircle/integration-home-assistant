// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Browsing and searching media.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::FakeHa;
use crate::schema::{Kind, check, texts};
use crate::server::State;

/// The messages this module answers.
pub(crate) const MESSAGES: &[&str] = &[
    "media_player/browse_media",
    "media_player/search_media",
    "media_source/search_media",
];

/// The media classes of Home Assistant.
const CLASSES: &[&str] = &[
    "album",
    "app",
    "artist",
    "channel",
    "composer",
    "contributing_artist",
    "directory",
    "episode",
    "game",
    "genre",
    "image",
    "movie",
    "music",
    "playlist",
    "podcast",
    "season",
    "track",
    "tv_show",
    "url",
    "video",
];

/// The media of the players and of the media sources.
#[derive(Debug, Default)]
pub(crate) struct Media {
    /// The top level of each player that can be browsed.
    roots: BTreeMap<String, MediaItem>,
    /// What a search finds, for each player that can be searched.
    found: BTreeMap<String, Vec<MediaItem>>,
    /// What a search in the media sources finds.
    found_in_sources: Option<Vec<MediaItem>>,
}

/// An item of the media library.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    title: String,
    class: String,
    content_type: String,
    content_id: String,
    playable: bool,
    expandable: bool,
    searchable: bool,
    thumbnail: Option<String>,
    children: Vec<MediaItem>,
}

impl MediaItem {
    /// An item with its title, its media class, and the content type and identifier with which it is
    /// played and browsed.
    pub fn new(title: &str, class: &str, content_type: &str, content_id: &str) -> Self {
        Self {
            title: title.to_owned(),
            class: class.to_owned(),
            content_type: content_type.to_owned(),
            content_id: content_id.to_owned(),
            playable: false,
            expandable: false,
            searchable: false,
            thumbnail: None,
            children: Vec::new(),
        }
    }

    /// It can be played.
    #[must_use]
    pub fn playable(mut self) -> Self {
        self.playable = true;
        self
    }

    /// It can be browsed, also without items in it.
    #[must_use]
    pub fn expandable(mut self) -> Self {
        self.expandable = true;
        self
    }

    /// A search can start here.
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// The address of its picture.
    #[must_use]
    pub fn thumbnail(mut self, address: &str) -> Self {
        self.thumbnail = Some(address.to_owned());
        self
    }

    /// The items in it. An item with children can be browsed.
    #[must_use]
    pub fn children(mut self, children: Vec<MediaItem>) -> Self {
        self.children = children;
        self
    }

    fn find(&self, content_id: &str) -> Option<&MediaItem> {
        if self.content_id == content_id {
            return Some(self);
        }
        self.children
            .iter()
            .find_map(|child| child.find(content_id))
    }

    /// The item itself, without what is in it.
    fn alone(&self) -> Value {
        let first = self.children.first();
        let children_class = first.map(|first| {
            let same = self.children.iter().all(|child| child.class == first.class);
            if same {
                first.class.as_str()
            } else {
                "directory"
            }
        });
        json!({
            "title": self.title,
            "media_class": self.class,
            "media_content_type": self.content_type,
            "media_content_id": self.content_id,
            "children_media_class": children_class,
            "can_play": self.playable,
            "can_expand": self.expandable || !self.children.is_empty(),
            "can_search": self.searchable,
            "search_media_classes": null,
            "thumbnail": self.thumbnail,
        })
    }

    /// The item with one level of what is in it.
    fn with_children(&self) -> Value {
        let mut item = self.alone();
        item["not_shown"] = 0.into();
        item["children"] = self.children.iter().map(MediaItem::alone).collect();
        item
    }
}

/// What a test puts into the media library.
impl FakeHa {
    /// Lets a media player be browsed, with this item as its top level.
    pub fn set_media(&self, entity_id: &str, root: MediaItem) {
        self.state().media.roots.insert(entity_id.to_owned(), root);
    }

    /// Lets a media player be searched. Every search finds these items.
    pub fn set_found(&self, entity_id: &str, items: Vec<MediaItem>) {
        self.state().media.found.insert(entity_id.to_owned(), items);
    }

    /// Lets the media sources be searched. Every search finds these items.
    pub fn set_found_in_sources(&self, items: Vec<MediaItem>) {
        self.state().media.found_in_sources = Some(items);
    }
}

fn found(items: &[MediaItem]) -> Value {
    let items: Vec<Value> = items.iter().map(MediaItem::with_children).collect();
    json!({"result": items})
}

impl State {
    pub(crate) fn media_message(
        &mut self,
        connection: usize,
        id: u64,
        kind: &str,
        message: &Value,
    ) -> Result<(), String> {
        let content_id = ("media_content_id", Kind::Text);
        let content_type = ("media_content_type", Kind::Text);
        let entity = ("entity_id", Kind::Text);
        let query = ("search_query", Kind::Text);
        let classes = ("media_filter_classes", Kind::Texts);
        match kind {
            "media_source/search_media" => check(message, &[query], &[content_id, classes])?,
            "media_player/search_media" => check(
                message,
                &[entity, query],
                &[content_id, content_type, classes],
            )?,
            _ => check(message, &[entity], &[content_id, content_type])?,
        }
        let wanted = &message[classes.0];
        let known = texts(wanted).iter().all(|c| CLASSES.contains(&c.as_str()));
        if !known || (wanted.is_string() && kind == "media_source/search_media") {
            return Err("not a valid value for data['media_filter_classes']".to_owned());
        }
        let answer = if kind == "media_source/search_media" {
            let source = message[content_id.0].as_str().unwrap_or("");
            match &self.media.found_in_sources {
                // All sources at once cannot be searched.
                Some(items) if !matches!(source, "" | "media-source://") => Ok(found(items)),
                _ => Err((
                    "search_media_failed",
                    format!("Search is not supported for media with content ID {source}"),
                )),
            }
        } else {
            if message.get(content_id.0).is_some() != message.get(content_type.0).is_some() {
                let both = "media_content_type and media_content_id must be provided together";
                return Err(both.to_owned());
            }
            self.player_media(kind, message)
        };
        match answer {
            Ok(result) => self.result(connection, id, &result),
            Err((code, text)) => self.error(connection, id, code, &text),
        }
        Ok(())
    }

    fn player_media(&self, kind: &str, message: &Value) -> Result<Value, (&'static str, String)> {
        let entity = message["entity_id"].as_str().unwrap_or("");
        if !entity.starts_with("media_player.") || self.entities.get(entity).is_none() {
            return Err(("entity_not_found", "Entity not found".into()));
        }
        if kind == "media_player/search_media" {
            let Some(items) = self.media.found.get(entity) else {
                let text = "Player does not support searching media";
                return Err(("not_supported", text.into()));
            };
            return Ok(found(items));
        }
        let Some(root) = self.media.roots.get(entity) else {
            let text = "Player does not support browsing media";
            return Err(("not_supported", text.into()));
        };
        let Some(content_id) = message["media_content_id"].as_str() else {
            return Ok(root.with_children());
        };
        match root.find(content_id) {
            Some(item) => Ok(item.with_children()),
            // The text is the one of the integration of the player.
            None => Err(("unknown_error", format!("Media not found: {content_id}"))),
        }
    }
}
