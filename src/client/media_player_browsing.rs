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
use uc_api::BrowseMediaItem;
use uc_api::intg::ws::{
    BrowseMediaMsgData, BrowseMediaResponseMsgData, SearchMediaResponseMsgData,
};
use uc_api::model::{Pagination, Paging};
use url::Url;

/// Maximum time to wait for a browse or search response from Home Assistant.
const MEDIA_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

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

        // https://developers.home-assistant.io/docs/core/entity/media-player/#browse-media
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

fn build_browse_request(id: u32, mut msg: BrowseMediaMsgData) -> HaBrowseMediaMsg {
    if msg
        .media_id
        .as_deref()
        .is_some_and(|media_id| media_id.starts_with("media-source://"))
    {
        return HaBrowseMediaMsg {
            id,
            msg_type: "media_source/browse_media".to_string(),
            entity_id: None,
            media_content_id: msg.media_id,
            media_content_type: None,
        };
    }

    // If both fields are absent, browse the player's root. Otherwise Home Assistant requires
    // media_content_id and media_content_type to be present together.
    if msg.media_id.is_none() && msg.media_type.is_some() {
        msg.media_id = Some(String::new());
    } else if msg.media_id.is_some() && msg.media_type.is_none() {
        msg.media_type = Some("".into());
    }

    HaBrowseMediaMsg {
        id,
        msg_type: "media_player/browse_media".to_string(),
        entity_id: Some(msg.entity_id),
        media_content_id: msg.media_id,
        media_content_type: msg.media_type.map(|v| v.as_str().to_string()),
    }
}

impl Handler<SearchMedia> for HomeAssistantClient {
    type Result = ResponseFuture<Result<SearchMediaResponseMsgData, ServiceError>>;

    fn handle(&mut self, msg: SearchMedia, ctx: &mut Self::Context) -> Self::Result {
        let mut msg = msg.0;
        let id = self.new_msg_id();
        let (tx, rx) = oneshot::channel();

        // media_content_type and media_content_id must be provided together
        // https://github.com/home-assistant/core/blob/2026.12.1/homeassistant/components/media_player/__init__.py#L415-L482
        if msg.media_id.is_none() && msg.media_type.is_some() {
            msg.media_id = Some("".to_string());
        } else if msg.media_id.is_some() && msg.media_type.is_none() {
            msg.media_type = Some("".into());
        }

        // Good thing HA is open source, another undocumented quirk about using different search commands:
        // a global media source must be searched with "media_source/search_media"!
        let (msg_type, entity_id) = if msg
            .media_id
            .as_ref()
            .map_or_default(|m| m.starts_with("media-source://"))
        {
            msg.media_type = None;
            ("media_source/search_media".to_string(), None)
        } else {
            ("media_player/search_media".to_string(), Some(msg.entity_id))
        };

        // https://developers.home-assistant.io/docs/core/entity/media-player/#search-media
        let req = HaSearchMediaMsg {
            id,
            msg_type,
            entity_id,
            search_query: msg.query,
            media_content_id: msg.media_id,
            media_content_type: msg.media_type.map(|v| v.as_str().to_string()),
            media_filter_classes: msg.filter.and_then(|f| f.media_classes),
        };

        if let Err(e) = self.send_json(serde_json::to_value(req).expect("Invalid struct"), ctx) {
            return_fut_err!(e);
        }
        self.open_requests.insert(id, OpenRequest::new(tx));

        let server = self.server.clone();
        Box::pin(async move {
            let resp = await_response(rx).await?;

            let ha_resp: HaSearchMediaResponse = serde_json::from_value(resp.msg)?;
            transform_search_response(server, ha_resp, msg.paging.unwrap_or_default())
        })
    }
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
    use super::build_browse_request;
    use serde_json::json;
    use uc_api::intg::ws::BrowseMediaMsgData;

    fn browse_request(media_id: Option<&str>, media_type: Option<&str>) -> serde_json::Value {
        let request = build_browse_request(
            1,
            BrowseMediaMsgData {
                entity_id: "media_player.test".to_string(),
                media_id: media_id.map(str::to_string),
                media_type: media_type.map(Into::into),
                stable_ids: None,
                paging: None,
            },
        );
        serde_json::to_value(request).unwrap()
    }

    #[test]
    fn browse_player_root_omits_media_scope() {
        assert_eq!(
            browse_request(None, None),
            json!({
                "id": 1,
                "type": "media_player/browse_media",
                "entity_id": "media_player.test"
            })
        );
    }

    #[test]
    fn browse_player_folder_always_sends_both_media_fields() {
        assert_eq!(
            browse_request(Some("folder"), None),
            json!({
                "id": 1,
                "type": "media_player/browse_media",
                "entity_id": "media_player.test",
                "media_content_id": "folder",
                "media_content_type": ""
            })
        );
    }

    #[test]
    fn browse_global_media_source_uses_media_source_endpoint() {
        assert_eq!(
            browse_request(
                Some("media-source://radio_browser/folder"),
                Some("music"),
            ),
            json!({
                "id": 1,
                "type": "media_source/browse_media",
                "media_content_id": "media-source://radio_browser/folder"
            })
        );
    }
}
