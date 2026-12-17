// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Home Assistant WebSocket service call handler.
//! Translates Remote Two's entity commands into HA `call_service` JSON messages.
//!
//! See <https://developers.home-assistant.io/docs/api/websocket/#calling-a-service> for further
//! information.

use crate::client::HomeAssistantClient;
use crate::client::messages::CallService;
use crate::client::model::{CallServiceMsg, Target};
use crate::errors::ServiceError;
use actix::Handler;
use log::info;
use std::time::Instant;
use uc_api::EntityType;

mod button;
mod climate;
mod cover;
mod light;
mod media_player;
mod number;
mod remote;
mod select;
mod switch;

impl Handler<CallService> for HomeAssistantClient {
    type Result = Result<(), ServiceError>;

    /// Convert a R2 `EntityCommand` to a HA `call_service` request and send it as WebSocket text
    /// message.  
    /// The conversion of the entity logic is delegated to entity specific functions in this crate.
    ///
    /// # Arguments
    ///
    /// * `msg`: Actor message containing the R2 `EntityCommand` structure.
    /// * `ctx`: Actor execution context
    ///
    /// returns: Result<(), ServiceError>
    fn handle(&mut self, msg: CallService, ctx: &mut Self::Context) -> Self::Result {
        let domain = match msg.command.entity_id.split_once('.') {
            None => return Err(ServiceError::BadRequest("Invalid entity_id format".into())),
            Some((l, _)) => l.to_string(),
        };
        // expected value of a number entity after the service call
        let mut expected_number_value = None;

        if msg.command.entity_type == EntityType::MediaPlayer
            && let Some(calls) = media_player::group_calls(&msg.command, &self.group_players)?
        {
            for call in calls {
                let (service, target, service_data) = call.into_service();
                info!("[{}] Calling {target} service '{service}'", self.id);
                let call_srv_msg = CallServiceMsg {
                    id: self.new_msg_id(),
                    msg_type: "call_service".to_string(),
                    domain: domain.clone(),
                    service: service.to_string(),
                    service_data,
                    target: Target { entity_id: target },
                };
                self.send_json(serde_json::to_value(call_srv_msg)?, ctx)?;
            }
            return Ok(());
        }

        // map Remote Two command name & parameters to HA service name and service_data payload
        let (service, service_data) = match msg.command.entity_type {
            EntityType::Button => button::handle_button(&msg.command),
            EntityType::Switch => switch::handle_switch(&msg.command),
            EntityType::Climate => climate::handle_climate(&msg.command),
            EntityType::Cover => cover::handle_cover(&msg.command),
            EntityType::Light => light::handle_light(&msg.command),
            EntityType::MediaPlayer => media_player::handle_media_player(&msg.command),
            EntityType::Remote => remote::handle_remote(&msg.command),
            EntityType::Select => select::handle_select(&msg.command),
            EntityType::Number => number::handle_number(
                &msg.command,
                &domain,
                self.number_states.get(&msg.command.entity_id),
                Instant::now(),
            )
            .map(|call| {
                expected_number_value = call.expected_value;
                (call.service, call.service_data)
            }),
            EntityType::Sensor => Err(ServiceError::BadRequest(
                "Sensor doesn't support sending commands to! Ignoring call".to_string(),
            )),
            EntityType::Activity | EntityType::Macro => Err(ServiceError::BadRequest(format!(
                "{} is an internal remote-core entity",
                msg.command.entity_type
            ))),
            EntityType::IrEmitter => Err(ServiceError::BadRequest(
                "IR-emitter not supported! Ignoring call".to_string(),
            )),
            EntityType::VoiceAssistant => Err(ServiceError::BadRequest(
                "Voice Assistant doesn't support sending entity service commands! Ignoring call"
                    .to_string(),
            )),
            entity_type => Err(ServiceError::BadRequest(format!(
                "{entity_type} entity is not supported! Ignoring call"
            ))),
        }?;
        info!(
            "[{}] Calling {} service '{service}'",
            self.id, msg.command.entity_id
        );

        let entity_id = msg.command.entity_id;
        let call_srv_msg = CallServiceMsg {
            id: self.new_msg_id(),
            msg_type: "call_service".to_string(),
            domain,
            service,
            service_data,
            target: Target {
                entity_id: entity_id.clone().into(),
            },
        };

        let msg = serde_json::to_value(call_srv_msg)?;
        self.send_json(msg, ctx)?;

        if let Some(value) = expected_number_value
            && let Some(number_state) = self.number_states.get_mut(&entity_id)
        {
            number_state.optimistic = Some((value, Instant::now()));
        }

        Ok(())

        // TODO wait for HA response message? If the service call fails we'll get a result back with "success: false"
        // However, some services take a long time to respond! E.g. Sonos might take 10 seconds if there's an issue with the network.
    }
}
