// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Home Assistant media player browsing and search implementation.

use crate::client::messages::{BrowseMedia, SearchMedia};
use crate::client::model::{
    HaBrowseMediaMsg, HaBrowseMediaResponse, HaBrowseMediaResult, HaSearchMediaMsg,
    HaSearchMediaResponse, OpenRequest, transform_media_error,
};
use crate::client::{HomeAssistantClient, set_album_art_proxy};
use crate::errors::ServiceError;
use crate::util::return_fut_err;
use actix::{Handler, ResponseFuture, fut};
use log::warn;
use std::time::Duration;
use tokio::sync::oneshot;
use uc_api::intg::ws::{
    BrowseMediaMsgData, BrowseMediaResponseMsgData, SearchMediaMsgData, SearchMediaResponseMsgData,
};
use uc_api::model::{Pagination, Paging};
use uc_api::{BrowseMediaItem, MediaContentType};
use url::Url;

/// Maximum time to wait for a browse or search response from Home Assistant.
const MEDIA_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// URI scheme of Home Assistant's global media sources, e.g. local media files or Radio Browser.
const MEDIA_SOURCE_URI_SCHEME: &str = "media-source://";

// filter out all known non-music sources
static FILTERED_MEDIA_CONTENT_ID: [&str; 7] = [
    "media-source://camera",
    "media-source://image",
    "media-source://image_upload",
    "media-source://synology_dsm", // Synology Photos
    "media-source://tts",
    "media-source://ai_task", // AI generated images
    "media-source://shelly",
];

impl Handler<BrowseMedia> for HomeAssistantClient {
    type Result = ResponseFuture<Result<BrowseMediaResponseMsgData, ServiceError>>;

    fn handle(&mut self, msg: BrowseMedia, ctx: &mut Self::Context) -> Self::Result {
        let mut msg = msg.0;
        let id = self.new_msg_id();
        let (tx, rx) = oneshot::channel();

        let paging = msg.paging.take().unwrap_or_default();
        let req = build_browse_request(id, msg);

        if let Err(e) = self.send_json(serde_json::to_value(req).expect("Invalid struct"), ctx) {
            return_fut_err!(e);
        }
        self.open_requests.insert(id, OpenRequest::new(tx));

        let server = self.server.clone();
        Box::pin(async move {
            let resp = await_response(rx).await?;

            let ha_resp: HaBrowseMediaResponse = serde_json::from_value(resp.msg)?;
            transform_browse_response(server, ha_resp, paging)
        })
    }
}

impl Handler<SearchMedia> for HomeAssistantClient {
    type Result = ResponseFuture<Result<SearchMediaResponseMsgData, ServiceError>>;

    fn handle(&mut self, msg: SearchMedia, ctx: &mut Self::Context) -> Self::Result {
        let mut msg = msg.0;
        let id = self.new_msg_id();
        let (tx, rx) = oneshot::channel();

        let paging = msg.paging.take().unwrap_or_default();
        let req = build_search_request(id, msg);

        if let Err(e) = self.send_json(serde_json::to_value(req).expect("Invalid struct"), ctx) {
            return_fut_err!(e);
        }
        self.open_requests.insert(id, OpenRequest::new(tx));

        let server = self.server.clone();
        Box::pin(async move {
            let resp = await_response(rx).await?;

            let ha_resp: HaSearchMediaResponse = serde_json::from_value(resp.msg)?;
            transform_search_response(server, ha_resp, paging)
        })
    }
}

/// Build the Home Assistant browse request.
///
/// Items of a global media source (`media-source://`) must also be browsed with the media-player command, and not with
/// `media_source/browse_media`: only the media-player entity filters out the items it cannot play, e.g. videos and cover
/// images for an audio player. Players embedding global media sources forward the request to the media source.
///
/// See <https://developers.home-assistant.io/docs/core/entity/media-player/#browse-media>
fn build_browse_request(id: u32, msg: BrowseMediaMsgData) -> HaBrowseMediaMsg {
    // https://github.com/home-assistant/core/blob/2026.12.1/homeassistant/components/media_player/__init__.py#L339-L412
    let (media_content_id, media_content_type) = media_scope(msg.media_id, msg.media_type);

    HaBrowseMediaMsg {
        id,
        msg_type: "media_player/browse_media".to_string(),
        entity_id: msg.entity_id,
        media_content_id,
        media_content_type,
    }
}

/// Build the Home Assistant search request.
///
/// See <https://developers.home-assistant.io/docs/core/entity/media-player/#search-media>
fn build_search_request(id: u32, msg: SearchMediaMsgData) -> HaSearchMediaMsg {
    // https://github.com/home-assistant/core/blob/2026.12.1/homeassistant/components/media_player/__init__.py#L415-L482
    let (media_content_id, mut media_content_type) = media_scope(msg.media_id, msg.media_type);

    // Good thing HA is open source, another undocumented quirk about using different search commands:
    // a global media source must be searched with "media_source/search_media"!
    let (msg_type, entity_id) = if media_content_id
        .as_ref()
        .map_or_default(|m| m.starts_with(MEDIA_SOURCE_URI_SCHEME))
    {
        media_content_type = None;
        ("media_source/search_media".to_string(), None)
    } else {
        ("media_player/search_media".to_string(), Some(msg.entity_id))
    };

    HaSearchMediaMsg {
        id,
        msg_type,
        entity_id,
        search_query: msg.query,
        media_content_id,
        media_content_type,
        media_filter_classes: msg.filter.and_then(|f| f.media_classes),
    }
}

/// Get the `media_content_id` and `media_content_type` fields for a media-player request.
///
/// Both fields are either absent for the root level, or must be provided together. A missing counterpart is set to an
/// empty string: this is a regular value in Home Assistant, but clients might omit it in the follow-up request.
fn media_scope(
    media_id: Option<String>,
    media_type: Option<MediaContentType>,
) -> (Option<String>, Option<String>) {
    let media_type = media_type.map(|v| v.as_str().to_string());
    if media_id.is_none() && media_type.is_none() {
        return (None, None);
    }
    (
        Some(media_id.unwrap_or_default()),
        Some(media_type.unwrap_or_default()),
    )
}

/// Wait for the HA response with a timeout, so a hanging HA media source cannot block the caller forever.
async fn await_response(
    rx: oneshot::Receiver<crate::client::model::ResponseMsg>,
) -> Result<crate::client::model::ResponseMsg, ServiceError> {
    match tokio::time::timeout(MEDIA_REQUEST_TIMEOUT, rx).await {
        Ok(Ok(resp)) => Ok(resp),
        Ok(Err(_)) => Err(ServiceError::InternalServerError("Channel closed".into())),
        Err(_) => Err(ServiceError::ServiceUnavailable(
            "Timeout waiting for Home Assistant media response".into(),
        )),
    }
}

fn transform_browse_response(
    server: Url,
    response: HaBrowseMediaResponse,
    paging: Paging,
) -> Result<BrowseMediaResponseMsgData, ServiceError> {
    if response.success
        && let Some(result) = response.result
    {
        Ok(map_ha_browse(server, result, paging))
    } else if let Some(error) = response.error {
        Err(transform_media_error(error))
    } else {
        Err(ServiceError::InternalServerError(format!(
            "HA returned error: {:?}",
            response.result
        )))
    }
}

fn map_ha_browse(
    server: Url,
    mut ha_resp: HaBrowseMediaResult,
    paging: Paging,
) -> BrowseMediaResponseMsgData {
    let mut total = 0;

    let mut items = Vec::with_capacity(if ha_resp.children.is_some() {
        paging.limit() as usize
    } else {
        0
    });

    if let Some(mut children) = ha_resp.children.take() {
        children.retain(|c| !FILTERED_MEDIA_CONTENT_ID.contains(&c.media_content_id.as_str()));

        // Fix invalid HA data: title is sometimes null! E.g., in the Squeezebox integration
        let original_total = children.len() as u32;
        children.retain(|c| c.title.is_some());
        total = children.len() as u32;

        if original_total != total {
            warn!(
                "Invalid HA browse result: removed {} child item(s) with null title",
                original_total - total
            );
        }

        items.extend(
            children
                .into_iter()
                .skip(paging.offset() as usize)
                .take(paging.limit() as usize)
                .map(|c| c.into())
                .map(|mut item: BrowseMediaItem| {
                    if let Some(thumbnail) = item.thumbnail.as_deref()
                        && let Some(url) = set_album_art_proxy(&server, thumbnail)
                    {
                        item.thumbnail = Some(url);
                    }
                    item
                }),
        );
    }

    let mut root: BrowseMediaItem = ha_resp.into();
    if let Some(thumbnail) = root.thumbnail.as_deref()
        && let Some(url) = set_album_art_proxy(&server, thumbnail)
    {
        root.thumbnail = Some(url);
    }
    if !items.is_empty() {
        root.items = Some(items);
    }

    BrowseMediaResponseMsgData {
        media: Some(root),
        pagination: Pagination::new(total, paging.limit(), paging.page()),
    }
}

fn transform_search_response(
    server: Url,
    response: HaSearchMediaResponse,
    paging: Paging,
) -> Result<SearchMediaResponseMsgData, ServiceError> {
    if response.success
        && let Some(result) = response.result
    {
        Ok(map_ha_search(
            server,
            result.result.unwrap_or_default(),
            paging,
        ))
    } else if let Some(error) = response.error {
        Err(transform_media_error(error))
    } else {
        Err(ServiceError::InternalServerError(format!(
            "HA returned error: {:?}",
            response.result
        )))
    }
}

fn map_ha_search(
    server: Url,
    mut ha_resp: Vec<HaBrowseMediaResult>,
    paging: Paging,
) -> SearchMediaResponseMsgData {
    ha_resp.retain(|c| !FILTERED_MEDIA_CONTENT_ID.contains(&c.media_content_id.as_str()));

    let original_total = ha_resp.len() as u32;
    ha_resp.retain(|c| c.title.is_some());
    let total = ha_resp.len() as u32;

    if original_total != total {
        warn!(
            "Invalid HA search result: removed {} item(s) with null title",
            original_total - total
        );
    }

    let items = ha_resp
        .into_iter()
        .skip(paging.offset() as usize)
        .take(paging.limit() as usize)
        .map(|c| c.into())
        .map(|mut item: BrowseMediaItem| {
            if let Some(thumbnail) = item.thumbnail.as_deref()
                && let Some(url) = set_album_art_proxy(&server, thumbnail)
            {
                item.thumbnail = Some(url);
            }
            item
        })
        .collect();

    SearchMediaResponseMsgData {
        media: items,
        pagination: Pagination::new(total, paging.limit(), paging.page()),
    }
}

#[cfg(test)]
mod tests {
    use super::{build_browse_request, build_search_request};
    use rstest::rstest;
    use serde_json::{Value, json};
    use uc_api::MediaClass;
    use uc_api::intg::ws::{BrowseMediaMsgData, SearchMediaFilter, SearchMediaMsgData};

    const ENTITY_ID: &str = "media_player.test";

    fn browse_request(media_id: Option<&str>, media_type: Option<&str>) -> Value {
        let request = build_browse_request(
            1,
            BrowseMediaMsgData {
                entity_id: ENTITY_ID.into(),
                media_id: media_id.map(Into::into),
                media_type: media_type.map(Into::into),
                stable_ids: None,
                paging: None,
            },
        );
        serde_json::to_value(request).unwrap()
    }

    fn search_request(
        media_id: Option<&str>,
        media_type: Option<&str>,
        media_classes: Option<Vec<MediaClass>>,
    ) -> Value {
        let request = build_search_request(
            1,
            SearchMediaMsgData {
                entity_id: ENTITY_ID.into(),
                query: "foo".into(),
                media_id: media_id.map(Into::into),
                media_type: media_type.map(Into::into),
                stable_ids: None,
                filter: media_classes.map(|media_classes| SearchMediaFilter {
                    media_classes: Some(media_classes),
                    artist: None,
                    album: None,
                }),
                paging: None,
            },
        );
        serde_json::to_value(request).unwrap()
    }

    #[test]
    fn browse_root_omits_media_scope() {
        assert_eq!(
            browse_request(None, None),
            json!({
                "id": 1,
                "type": "media_player/browse_media",
                "entity_id": ENTITY_ID
            })
        );
    }

    #[rstest]
    #[case::id_and_type(Some("42"), Some("album"), "42", "album")]
    // Sonos favorites (#138)
    #[case::empty_id(Some(""), Some("favorites"), "", "favorites")]
    #[case::missing_id(None, Some("favorites"), "", "favorites")]
    // all HEOS items have an empty media content type
    #[case::missing_type(
        Some("heos://media/1028/heos_service?name=Favorites"),
        None,
        "heos://media/1028/heos_service?name=Favorites",
        ""
    )]
    fn browse_item_always_sends_both_media_fields(
        #[case] media_id: Option<&str>,
        #[case] media_type: Option<&str>,
        #[case] expected_id: &str,
        #[case] expected_type: &str,
    ) {
        assert_eq!(
            browse_request(media_id, media_type),
            json!({
                "id": 1,
                "type": "media_player/browse_media",
                "entity_id": ENTITY_ID,
                "media_content_id": expected_id,
                "media_content_type": expected_type
            })
        );
    }

    /// The media-player entity must be used to filter out media items it cannot play.
    #[rstest]
    #[case::source_root("media-source://media_source", Some("app"), "app")]
    // subfolders of local media have an empty media content type
    #[case::subfolder("media-source://media_source/local/Music", None, "")]
    fn browse_global_media_source_uses_media_player(
        #[case] media_id: &str,
        #[case] media_type: Option<&str>,
        #[case] expected_type: &str,
    ) {
        assert_eq!(
            browse_request(Some(media_id), media_type),
            json!({
                "id": 1,
                "type": "media_player/browse_media",
                "entity_id": ENTITY_ID,
                "media_content_id": media_id,
                "media_content_type": expected_type
            })
        );
    }

    #[test]
    fn search_root_omits_media_scope() {
        assert_eq!(
            search_request(None, None, None),
            json!({
                "id": 1,
                "type": "media_player/search_media",
                "entity_id": ENTITY_ID,
                "search_query": "foo"
            })
        );
    }

    #[rstest]
    #[case::id_and_type(Some("42"), Some("album"), "42", "album")]
    #[case::missing_id(None, Some("favorites"), "", "favorites")]
    #[case::missing_type(Some("42"), None, "42", "")]
    fn search_player_library_always_sends_both_media_fields(
        #[case] media_id: Option<&str>,
        #[case] media_type: Option<&str>,
        #[case] expected_id: &str,
        #[case] expected_type: &str,
    ) {
        assert_eq!(
            search_request(media_id, media_type, None),
            json!({
                "id": 1,
                "type": "media_player/search_media",
                "entity_id": ENTITY_ID,
                "search_query": "foo",
                "media_content_id": expected_id,
                "media_content_type": expected_type
            })
        );
    }

    #[rstest]
    #[case(Some("app"))]
    #[case(None)]
    fn search_global_media_source_uses_media_source(#[case] media_type: Option<&str>) {
        assert_eq!(
            search_request(
                Some("media-source://radio_browser"),
                media_type,
                Some(vec![MediaClass::Music])
            ),
            json!({
                "id": 1,
                "type": "media_source/search_media",
                "search_query": "foo",
                "media_content_id": "media-source://radio_browser",
                "media_filter_classes": ["music"]
            })
        );
    }
}
