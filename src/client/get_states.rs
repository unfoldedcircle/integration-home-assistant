// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Actix actor handler implementation for the `GetStates` message

use std::str::FromStr;

use crate::client::HomeAssistantClient;
use crate::client::entity::*;
use crate::client::entity_registry::fetch_sensor_display;
use crate::client::messages::{CallListAssistPipelines, GetStates};
use crate::errors::ServiceError;
use actix::{ActorFutureExt, AsyncContext, Handler, ResponseActFuture, WrapFuture};
use log::{debug, error, info, warn};
use serde_json::{Value, json};
use uc_api::EntityType;
use uc_api::intg::AvailableIntgEntity;

impl Handler<GetStates> for HomeAssistantClient {
    type Result = ResponseActFuture<Self, Result<(), ServiceError>>;

    // TODO cleanup: almost same code as GetAvailableEntities, only difference is subscribed_entities vs parameter in GetStates
    fn handle(&mut self, msg: GetStates, ctx: &mut Self::Context) -> Self::Result {
        debug!("[{}] GetStates from '{}'", self.id, msg.remote_id);
        self.remote_id = msg.remote_id;

        let ha_client = ctx.address();
        Box::pin(
            async move {
                // Retrieve available assist pipelines and map them to UC voice-assistant entities
                // This is best effort, old HA setups might return an error
                let pipelines = match ha_client.send(CallListAssistPipelines::default()).await {
                    Ok(Ok(result)) => Some(result),
                    Ok(Err(e)) => {
                        error!("Failed to retrieve Home Assistant assist pipelines: {e}");
                        None
                    }
                    Err(e) => {
                        error!("Failed to send CallListAssistPipelines: {e}");
                        None
                    }
                };
                // Retrieve the sensor display precisions and state translations. Best effort as
                // well.
                let sensor_display = fetch_sensor_display(&ha_client).await;
                (pipelines, sensor_display)
            }
            .into_actor(self) // converts future to ActorFuture
            .map(move |(result, sensor_display), act, ctx| {
                if let Some(result) = result {
                    info!("Got assist pipelines: {result:?}");
                    act.assist_pipelines = Some(result);
                }
                if let Some(sensor_display) = sensor_display {
                    act.set_sensor_display(sensor_display);
                }
                // Retrieve Home Assistant entities
                let id = act.new_msg_id();
                // Use the same message id for get states and get available entities (same result format)
                act.entity_states_id = Some(id);
                // Try to subscribe again to custom events if not already done when
                // GetStates command is received from the remote
                act.send_uc_info_command(ctx);
                // If UC HA component available, get states only on given (subscribed) entities
                if act.uc_ha_component {
                    act.send_json(
                        json!(
                            {
                                "id": id,
                                "type": "unfoldedcircle/entities/states",
                                "data": {
                                    "entity_ids": msg.entity_ids,
                                    "client_id": act.remote_id
                                }
                            }
                        ),
                        ctx,
                    )
                } else {
                    act.send_json(
                        json!(
                            {"id": id, "type": "get_states"}
                        ),
                        ctx,
                    )
                }
            }),
        )
    }
}

impl HomeAssistantClient {
    pub(crate) fn handle_get_states_result(
        &mut self,
        entities: Vec<Value>,
    ) -> Result<Vec<AvailableIntgEntity>, ServiceError> {
        let mut available = Vec::with_capacity(32);

        // the group candidates of a media player are the other players: get them all first
        for entity in &entities {
            if let Some(entity_id) = entity.get("entity_id").and_then(|v| v.as_str())
                && entity_id.starts_with("media_player.")
            {
                let attr = entity.get("attributes").and_then(|v| v.as_object());
                self.group_players.update(entity_id, attr);
            }
        }

        for mut entity in entities {
            let entity_id = entity
                .get("entity_id")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let entity_id = entity_id.to_string();
            let error_id = entity_id.to_string();
            let entity_type = match entity_id.split_once('.') {
                None => {
                    error!(
                        "[{}] Invalid entity_id format, missing dot to extract domain: {entity_id}",
                        self.id
                    );
                    continue; // best effort
                }
                // map different entity type names
                Some((domain, _)) => match domain {
                    "input_boolean" => "switch",
                    "binary_sensor" => "sensor",
                    "input_button" => "button",
                    "input_select" => "select",
                    "input_number" | "counter" => "number",
                    "script" => "button",
                    "scene" => "button",
                    v => v,
                },
            };

            let entity_type = match EntityType::from_str(entity_type) {
                Err(_) => {
                    debug!("[{}] Filtering non-supported entity: {entity_id}", self.id);
                    continue;
                }
                Ok(v) => v,
            };

            let state = entity
                .get("state")
                .and_then(|v| v.as_str())
                .map(|v| v.to_string())
                .unwrap_or_default();
            let attr = match entity.get_mut("attributes").and_then(|v| v.as_object_mut()) {
                None => {
                    warn!(
                        "[{}] Could not convert HASS entity {error_id}: missing attributes",
                        self.id
                    );
                    continue;
                }
                Some(o) => o,
            };

            let avail_entity = match entity_type {
                EntityType::Button => convert_button_entity(entity_id, state, attr),
                EntityType::Switch => convert_switch_entity(entity_id, state, attr),
                EntityType::Climate => convert_climate_entity(entity_id, state, attr),
                EntityType::Cover => convert_cover_entity(entity_id, state, attr),
                EntityType::Light => convert_light_entity(entity_id, state, attr),
                EntityType::MediaPlayer => {
                    let group_members = GroupPlayers::ha_group_members(attr);
                    convert_media_player_entity(&self.server, entity_id, state, attr).map(
                        |mut entity| {
                            if let (Some(members), Some(attributes)) =
                                (group_members, entity.attributes.as_mut())
                            {
                                self.group_players.apply(
                                    &entity.entity_id,
                                    members,
                                    attributes,
                                    false,
                                );
                            }
                            entity
                        },
                    )
                }
                EntityType::Remote => convert_remote_entity(entity_id, state, attr),
                EntityType::Sensor => {
                    let precision = self.display_precisions.get(&entity_id).copied();
                    let device_class = sensor_device_class(Some(attr));
                    convert_sensor_entity(entity_id, state, attr, precision).map(|mut entity| {
                        if let Some(attributes) = entity.attributes.as_mut() {
                            self.sensor_translations.apply(
                                &entity.entity_id,
                                device_class.as_deref(),
                                attributes,
                            );
                        }
                        entity
                    })
                }
                EntityType::IrEmitter => {
                    // no related HA entity
                    continue;
                }
                // internal core entities for the moment
                EntityType::Activity | EntityType::Macro => {
                    info!("[{}] skipping internal entity {entity_type}", self.id);
                    continue;
                }
                EntityType::Select => convert_select_entity(entity_id, state, attr),
                EntityType::Number => {
                    convert_number_entity(entity_id, state, attr).map(|(entity, number_state)| {
                        self.update_number_state(&entity.entity_id, number_state);
                        entity
                    })
                }
                EntityType::VoiceAssistant => {
                    // mapped from HA assist pipeline to UC entity
                    continue;
                }
                _ => {
                    debug!("[{}] Filtering non-supported entity: {error_id}", self.id);
                    continue;
                }
            };

            match avail_entity {
                Ok(entity) => available.push(entity),
                Err(e) => warn!(
                    "[{}] Could not convert HASS entity {error_id}: {e:?}",
                    self.id
                ),
            }
        }

        Ok(available)
    }
}
