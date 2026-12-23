// Copyright (c) 2022 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Home Assistant client WebSocket API implementation with Actix actors.

use std::collections::{HashMap, HashSet};
use std::env;
use std::time::{Duration, Instant};

use crate::APP_VERSION;
use crate::Controller;
use crate::client::messages::{
    AvailableEntities, ConnectionEvent, ConnectionState, SetAvailableEntities,
};
use crate::client::model::{
    AssistPipelineEvent, AssistSession, Event, GetPipelinesResult, OpenRequest, ResponseMsg,
};
use crate::configuration::{
    ENV_DISABLE_CERT_VERIFICATION, ENV_HASS_MSG_TRACING, HeartbeatSettings, HomeAssistantSettings,
};
use crate::errors::ServiceError;
use crate::util::bool_from_env;
use actix::{Actor, Addr, AsyncContext, Context, SpawnHandle};
use actix_ws_client::{GenericWebSocketClient, SendBinary, SendText, WebSocketConfig};
use bytes::Bytes;
use log::{debug, error, info, warn};
use messages::Close;
use serde::de::Error;
use serde_json::{Map, Value, json};
use std::sync::atomic::{AtomicU32, Ordering};
use uc_api::intg::EntityCommand;
use url::Url;
use ws_handler::WsBridge;

mod actor;
pub mod assist;
mod clock;
mod close_handler;
mod entity;
mod entity_registry;
mod event;
mod get_entities;
mod get_states;
mod media_player_browsing;
mod media_player_queue;
pub mod messages;
pub use clock::{HaClock, SharedHaClock};
pub mod model;
mod service;
mod set_remote_id;
mod subscribed_entities;
mod translations;
mod ws_handler;

static CLIENT_SEQ: AtomicU32 = AtomicU32::new(1);

pub struct HomeAssistantClient {
    /// Unique HA client id
    id: String,
    /// Home Assistant WebSocket API URL
    url: Url,
    /// Base server address for media image access (e.g. <http://hassio.local:8123>)
    server: Url,
    /// HA request message id
    ws_id: u32,
    access_token: String,
    /// True if custom HA component is detected and will use optimized workflows
    uc_ha_component: bool,
    /// Request id of `unfoldedcircle/info` to check after UC HA component
    uc_ha_component_info_id: Option<u32>,
    /// Check interval of UC HA component in seconds
    uc_ha_component_check_interval: Duration,
    /// Check duration of UC HA component after authentication to HA in seconds
    uc_ha_component_check_duration: Option<Duration>,
    /// Poller handle for checking the UC HA component
    uc_ha_comp_check_handle: Option<SpawnHandle>,
    /// True if subscription to standard events has been done request.
    subscribed_events: bool,

    // TODO replace individual `subscribe_*_id` event ids with the generic `open_requests` callback
    /// request id of the last `subscribe_events` request. This id will be used in the result and event messages.
    subscribe_standard_events_id: Option<u32>,
    /// request id of the last `unfoldedcircle/event/entities/subscribe` request. This id will be used in the result and event messages.
    subscribe_uc_events_id: Option<u32>,
    /// request id of the last `unfoldedcircle/event/configure/subscribe` request. This id will be used in the result and event messages.
    subscribe_configure_id: Option<u32>,
    // END replace
    /// sent request messages waiting for a response. Map: HA request ID -> waiting receiver information
    open_requests: HashMap<u32, OpenRequest>,
    /// open assist pipeline sessions. Map: HA request ID -> assist session data
    assist_sessions: HashMap<u32, AssistSession>,
    assist_pipelines: Option<GetPipelinesResult>,
    entity_states_id: Option<u32>,
    /// Cached number entity states for command processing. Map: HA entity ID -> number state
    number_states: HashMap<String, entity::NumberState>,
    /// Color temperature ranges of the lights, to convert a color temperature command.
    /// Map: HA entity ID -> range in Kelvin
    light_color_temp_ranges: HashMap<String, entity::ColorTempRange>,
    /// Display precisions of HA sensors, refreshed when retrieving the entity states.
    /// Map: HA entity ID -> display precision
    display_precisions: HashMap<String, u32>,
    /// State translations of HA sensors, refreshed with the display precisions.
    sensor_translations: translations::SensorTranslations,
    /// HA language code of the sensor state translations: the language of the Remote.
    language: String,
    /// Clock difference to the Home Assistant server, shared with the clients before and after
    /// this one.
    ha_clock: SharedHaClock,
    /// WebSocket client actor. Owns the connection: connects, reconnects with backoff and sends
    /// the keep-alive ping frames if enabled.
    ws: Addr<GenericWebSocketClient<WsBridge>>,
    /// True while the WebSocket connection is established.
    connected: bool,
    /// Configured maximum number of reconnect attempts, 0 = unlimited. For logging only.
    max_reconnect_attempts: u32,
    controller_actor: Addr<Controller>,
    /// Last heart beat timestamp.
    last_hb: Instant,
    heartbeat: HeartbeatSettings,
    /// Handle of the scheduled API message heartbeat.
    heartbeat_handle: Option<SpawnHandle>,
    /// Enable incoming websocket message tracing: log every message.
    msg_tracing_in: bool,
    /// Enable outgoing websocket message tracing: log every message, except messages with key
    /// `access_token`.
    msg_tracing_out: bool,
    subscribed_entities: HashSet<String>,
    authenticated: bool,
    remote_id: String,
}

impl HomeAssistantClient {
    /// Create a new unique client identifier for the given HA server URL.
    ///
    /// The identifier is created by the controller before the connection is established, so the
    /// controller can attribute all client events, including a `Closed` event before the client
    /// was fully connected.
    pub fn new_client_id(url: &Url) -> String {
        let host = url.host_str().unwrap_or(url.as_str());
        let port = url.port_or_known_default().unwrap_or_default();
        format!(
            "{}:{}-{}",
            host,
            port,
            CLIENT_SEQ.fetch_add(1, Ordering::SeqCst)
        )
    }

    /// Start a new client which connects to the given Home Assistant server and keeps the
    /// connection alive: it reconnects with the configured reconnect settings until it is closed
    /// with a [`Close`] message, or the maximum number of reconnect attempts is reached.
    ///
    /// Connection state changes are reported to the controller with [`ConnectionEvent`]s.
    pub fn start(
        id: String,
        url: Url,
        controller_actor: Addr<Controller>,
        access_token: String,
        settings: &HomeAssistantSettings,
        ha_clock: SharedHaClock,
    ) -> Result<Addr<Self>, ServiceError> {
        let ctx = Context::new();
        let ws = GenericWebSocketClient::new(
            id.clone(),
            url.as_str(),
            websocket_config(settings)?,
            WsBridge::new(ctx.address().downgrade()),
        )
        .map_err(|e| ServiceError::BadRequest(format!("Invalid Home Assistant URL {url}: {e}")))?
        .start();

        let scheme = url.scheme();
        let msg_tracing = env::var(ENV_HASS_MSG_TRACING).unwrap_or_default();
        let client = HomeAssistantClient {
            id,
            server: {
                let mut server = url.clone();
                server
                    .set_scheme(if scheme == "wss" { "https" } else { "http" })
                    .expect("invalid scheme");
                server.set_path("");
                server
            },
            url,
            ws_id: 0,
            access_token,
            subscribed_events: false,
            subscribe_standard_events_id: None,
            subscribe_uc_events_id: None,
            entity_states_id: None,
            number_states: Default::default(),
            light_color_temp_ranges: Default::default(),
            display_precisions: Default::default(),
            sensor_translations: Default::default(),
            language: "en".to_string(),
            ha_clock,
            subscribe_configure_id: None,
            ws,
            connected: false,
            max_reconnect_attempts: settings.reconnect.attempts,
            controller_actor,
            last_hb: Instant::now(),
            heartbeat: settings.heartbeat,
            heartbeat_handle: None,
            msg_tracing_in: msg_tracing == "all" || msg_tracing == "in",
            msg_tracing_out: msg_tracing == "all" || msg_tracing == "out",
            uc_ha_component: false,
            uc_ha_component_info_id: None,
            subscribed_entities: HashSet::new(),
            authenticated: false,
            remote_id: "".to_string(),
            uc_ha_component_check_interval: Duration::from_secs(5),
            uc_ha_component_check_duration: None, // check forever
            uc_ha_comp_check_handle: None,
            open_requests: Default::default(),
            assist_sessions: Default::default(),
            assist_pipelines: None,
        };
        Ok(ctx.run(client))
    }

    fn new_msg_id(&mut self) -> u32 {
        self.ws_id += 1;
        self.ws_id
    }

    /// Start the heartbeat with Home Assistant API ping messages for the current connection.
    ///
    /// Not used with WebSocket ping frames: they are sent and monitored by the WebSocket client.
    fn heartbeat(&mut self, ctx: &mut Context<Self>) {
        if self.heartbeat.interval.is_zero() {
            warn!("[{}] Websocket server heartbeat is disabled", self.id);
            return;
        }
        if self.heartbeat.ping_frames {
            return;
        }

        self.heartbeat_handle = Some(ctx.run_later(self.heartbeat.interval, |act, ctx| {
            if !act.connected {
                return;
            }
            // check server heartbeats
            if !act.heartbeat.timeout.is_zero()
                && Instant::now().duration_since(act.last_hb) > act.heartbeat.timeout
            {
                // heartbeat timed out
                error!(
                    "[{}] Websocket server heartbeat failed, disconnecting!",
                    act.id
                );
                act.close(Close::heartbeat_timeout(), ctx);
                return;
            }

            let id = act.new_msg_id();
            if act
                .send_json(json!({"id": id, "type": "ping"}), ctx)
                .is_ok()
            {
                act.heartbeat(ctx);
            }
        }));
    }

    fn on_text_message(&mut self, txt: Bytes, ctx: &mut Context<HomeAssistantClient>) {
        if self.msg_tracing_in {
            debug!("[{}] -> {}", self.id, String::from_utf8_lossy(txt.as_ref()));
        }

        let mut msg = match json_object_from_text_msg(&self.id, txt.as_ref()) {
            Ok(m) => m,
            Err(_) => {
                ctx.notify(Close::invalid());
                return;
            }
        };

        let object_msg = msg.as_object_mut().unwrap(); // is_object() checked in json_object_from_text_msg!

        let id = object_msg
            .get("id")
            .and_then(|v| v.as_u64())
            .unwrap_or_default() as u32;
        match object_msg
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
        {
            "event" => {
                self.handle_event_message(id, object_msg);
            }
            // result messages : sent by HA in response of a previous request, including :
            // - Check for UC HA component (id=uc_ha_component_info_id) with unfoldedcircle/info,
            // - Subscription to standard HA events (id=subscribe_standard_events_id)
            //   with subscribe_events
            // - Request for all entity states (id=entity_states_id) with get_states
            "result" => {
                self.remove_expired_requests();
                let success = object_msg
                    .get("success")
                    .and_then(|v| v.as_bool())
                    .unwrap_or_default();
                if Some(id) == self.uc_ha_component_info_id {
                    debug!(
                        "[{}] Received HA response for unfoldedcircle/info custom event ({success})",
                        self.id
                    );
                    // If the unfoldedcircle/info message type is unknown, the UC HA component is not
                    // installed then we switch back to standard HA events
                    if !success {
                        if !self.subscribed_events {
                            self.subscribe_standard_events(ctx);
                        }
                        return;
                    } else {
                        self.controller_actor.do_send(ConnectionEvent {
                            client_id: self.id.clone(),
                            state: ConnectionState::Connected,
                        });
                    }
                    // else subscribe to UC events :
                    self.uc_ha_component = true;

                    // If standard events have been subscribed, unsubscribe them
                    if self.subscribed_events {
                        self.unsubscribe_standard_events(ctx);
                    }

                    // Subscribe to configuration change events (new entities to subscribe)
                    // from Home Assistant
                    self.unsubscribe_uc_configuration(ctx);
                    self.subscribe_uc_configuration(ctx);

                    // Subscribe to states changed on subscribed entities
                    self.unsubscribe_uc_events(ctx);
                    self.subscribe_uc_events(ctx);
                } else if Some(id) == self.subscribe_configure_id {
                    debug!(
                        "[{}] Received HA response for unfoldedcircle/event/configure/subscribe event ({success})",
                        self.id
                    );
                    if !success {
                        error!(
                            "[{}] unfoldedcircle/event/configure/subscribe subscription event failed",
                            self.id
                        );
                        self.subscribe_configure_id = None
                    }
                } else if Some(id) == self.subscribe_uc_events_id {
                    debug!(
                        "[{}] Received HA response for unfoldedcircle/event/entities/subscribe ({success})",
                        self.id
                    );
                    if !success {
                        error!(
                            "[{}] unfoldedcircle/event/entities/subscribe subscription event failed",
                            self.id
                        );
                        self.subscribe_uc_events_id = None
                    } else {
                        self.controller_actor.do_send(ConnectionEvent {
                            client_id: self.id.clone(),
                            state: ConnectionState::Connected,
                        });
                    }
                } else if Some(id) == self.subscribe_standard_events_id {
                    self.subscribed_events = success;
                    if self.subscribed_events {
                        debug!("[{}] Subscribed to state changes", self.id);
                        self.controller_actor.do_send(ConnectionEvent {
                            client_id: self.id.clone(),
                            state: ConnectionState::Connected,
                        });
                    } else {
                        ctx.notify(Close::invalid());
                    }
                } else if Some(id) == self.entity_states_id {
                    if !success {
                        error!("[{}] get_states request failed", self.id);
                        ctx.notify(Close::invalid());
                    }

                    if let Some(entities) =
                        object_msg.get_mut("result").and_then(|v| v.as_array_mut())
                    {
                        // this looks ugly! Is there a better way to get ownership of the array?
                        let entities: Vec<Value> = entities.iter_mut().map(|v| v.take()).collect();
                        match self.handle_get_states_result(entities) {
                            Ok(mut entities) => {
                                entities.extend(self.get_voice_assistant_entities());
                                if let Err(e) = self.controller_actor.try_send(AvailableEntities {
                                    client_id: self.id.clone(),
                                    entities,
                                }) {
                                    error!(
                                        "[{}] Error handling HA get_states result: {e:?}",
                                        self.id
                                    );
                                }
                            }
                            Err(e) => {
                                error!("[{}] Error handling HA get_states result: {e:?}", self.id);
                            }
                        }
                    }
                } else if let Some(mut request) = self.open_requests.remove(&id)
                    && let Some(tx) = request.tx.take()
                {
                    // Notify the waiting caller with the result
                    let response = ResponseMsg { id, success, msg };
                    if tx.send(response).is_ok() {
                        debug!("[{}] Notified waiting request: {id}", self.id);
                    } else {
                        debug!("[{}] Waiting request went away: {id}", self.id);
                        // most likely due to a timeout
                    }
                }
            }
            "auth_required" => {
                if let Err(e) = self.send_json(
                    json!({ "type": "auth", "access_token": self.access_token}),
                    ctx,
                ) {
                    error!("[{}] Error sending auth to HA: {e:?}", self.id);
                    ctx.notify(Close::invalid());
                }
            }
            "auth_invalid" => {
                error!(
                    "[{}] Invalid authentication! {}",
                    self.id,
                    object_msg
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                );
                self.controller_actor.do_send(ConnectionEvent {
                    client_id: self.id.clone(),
                    state: ConnectionState::AuthenticationFailed,
                });
                // Home Assistant closes the connection after a failed authentication. Don't
                // reconnect: retrying an invalid token gets the client banned.
                self.close(Close::default(), ctx);
            }
            "auth_ok" => {
                self.authenticated = true;
                info!(
                    "[{}] Authentication OK. HA version: {}",
                    self.id,
                    object_msg
                        .get("ha_version")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                );

                // Instead of subscribing to standard events which sends events from all entities
                // we check after the UC HA component then fall back to standard HA events
                // However the custom messages won't be available right after HA restart so
                // we will have to try again
                // Note : this check should be done right after authentication EXCEPT that
                // if auth occurs right after HA reboots, custom events won't be available yet
                // We will have to check after custom events later if unavailable
                self.send_uc_info_command(ctx);
                // Sensor display precisions and state translations for entity change events, in
                // case the Remote doesn't retrieve the entity states after a reconnect.
                self.refresh_sensor_display(ctx);
                // Store start time of HA so that we check regularly after custom events
                let ha_start_time = Instant::now();
                self.check_uc_ha_component(ctx, ha_start_time);
            }
            "pong" => self.last_hb = Instant::now(),
            _ => {}
        }
    }

    /// Handle received HA event
    ///
    /// # Arguments
    ///
    /// * `id`: event ID
    /// * `object_msg`: JSON Map representation of the HA event message
    fn handle_event_message(&mut self, id: u32, msg: &mut Map<String, Value>) {
        // only handle events with matching event subscription id
        match Some(id) {
            // entity change event: same format received weather it is a standard event or a uc event
            event_id
                if event_id == self.subscribe_standard_events_id
                    || event_id == self.subscribe_uc_events_id =>
            {
                let event =
                    serde_json::from_value::<Event>(msg.remove("event").unwrap_or(Value::Null));
                if let Ok(event) = event
                    && let Err(e) = self.handle_entity_event(event)
                {
                    error!("[{}] Error handling HA state_changed event: {e:?}", self.id);
                }
            }
            event_id if event_id == self.subscribe_configure_id => {
                debug!(
                    "[{}] Received request from HA for configuring subscribed entities",
                    self.id
                );
                if let Some(entities) = msg.get_mut("event").and_then(|v| v.as_object_mut()) {
                    // TODO : not sure about how it should be done => for @Markus
                    //  - We send here a get_state_result notification to the controller in order to update available entities
                    //  - But this request is at the initiative of the client, not the result of the "reload" entities request
                    //  - Maybe this list should be stored on the client and sent when requested by the controller
                    //  - But in that case how to reset the list of available entities to the full list from HA ?
                    //    ex : after configuring entities from HA, the user may want to add an entity from the remote
                    //         but in that case he won't have the full list (only the subscribed ones)
                    //  Obviously the research of entities in the remote's form on HA integration page should be dynamic
                    //  after each keypress/filter applied, a request should be done to the client then to HA to
                    //  get corresponding results
                    if let Some(entities) = entities.get_mut("data").and_then(|v| v.as_array_mut())
                    {
                        debug!("[{}] {}", self.id, "Sending new entities to subscribe to");
                        // this looks ugly! Is there a better way to get ownership of the array?
                        let entities: Vec<Value> = entities.iter_mut().map(|v| v.take()).collect();
                        match self.handle_get_states_result(entities) {
                            Ok(entities) => {
                                if let Err(e) =
                                    self.controller_actor.try_send(SetAvailableEntities {
                                        client_id: self.id.clone(),
                                        entities,
                                    })
                                {
                                    error!(
                                        "[{}] Error handling HA set available entities result: {e:?}",
                                        self.id
                                    );
                                }
                            }
                            Err(e) => {
                                error!(
                                    "[{}] Error handling HA set available entities result: {e:?}",
                                    self.id
                                );
                            }
                        }
                    }
                }
            }
            _event_id if self.assist_sessions.contains_key(&id) => {
                let event = serde_json::from_value::<AssistPipelineEvent>(
                    msg.remove("event").unwrap_or(Value::Null),
                );
                if let Ok(event) = event
                    && let Err(e) = self.handle_assist_pipeline_event(id, event)
                {
                    error!("[{}] Error handling assist pipeline event: {e:?}", self.id);
                }
            }
            _ => {
                debug!(
                    "[{}] Ignoring event with non matching event subscription id {id}",
                    self.id
                );
            }
        }
    }

    fn on_binary_message(&mut self, _: Bytes, ctx: &mut Context<HomeAssistantClient>) {
        error!("[{}] Binary messages not supported! Disconnecting", self.id);
        ctx.notify(Close::unsupported());
        self.authenticated = false;
    }

    fn send_json(
        &mut self,
        msg: Value,
        _ctx: &mut Context<HomeAssistantClient>,
    ) -> Result<(), ServiceError> {
        let obj = msg.as_object().ok_or(ServiceError::BadRequest(
            "json message must be an object".into(),
        ))?;
        let name = obj.get("type").and_then(|v| v.as_str()).unwrap_or("?");
        let msg = msg.to_string();
        // hide access token in tracing mode
        if self.msg_tracing_out && !obj.contains_key("access_token") {
            debug!("[{}] <- {msg}", self.id);
        } else {
            debug!("[{}] <- {name}", self.id);
        }
        if !self.connected {
            warn!("[{}] Could not send {name}: not connected", self.id);
            return Err(ServiceError::NotConnected);
        }
        // Queued by the WebSocket client. A failed write ends the connection, which is reported
        // as a connection event.
        self.ws.do_send(SendText::new(msg));
        Ok(())
    }

    fn send_binary(&mut self, data: Bytes, name: &str) -> Result<(), ServiceError> {
        if self.msg_tracing_out {
            debug!("[{}] <- BINARY ({})", self.id, data.len());
        } else {
            debug!("[{}] <- {}", self.id, name);
        }
        if !self.connected {
            warn!("[{}] Could not send {name}: not connected", self.id);
            return Err(ServiceError::NotConnected);
        }
        self.ws.do_send(SendBinary::new(data));
        Ok(())
    }

    fn send_uc_info_command(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        debug!(
            "[{}] UC Home assistant component: {:?}",
            self.id, self.uc_ha_component
        );
        if !self.uc_ha_component {
            self.uc_ha_component_info_id = Some(self.new_msg_id());
            if let Err(e) = self.send_json(
                json!({
                  "id": self.uc_ha_component_info_id,
                  "type": "unfoldedcircle/info"
                }),
                ctx,
            ) {
                debug!(
                    "[{}] UC Home assistant component not installed. Switching to standard HA: {:?}",
                    self.id, e
                );
            }
        }
    }

    /// Unsubscribe to standard HA events
    fn unsubscribe_standard_events(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        debug!("[{}] Unsubscribe standard events get_states", self.id);
        let id = Some(self.new_msg_id());
        if let Err(e) = self.send_json(
            json!({
              "id": id,
              "type": "unsubscribe_events",
              "subscription": self.subscribe_standard_events_id.unwrap(),
            }),
            ctx,
        ) {
            error!(
                "[{}] Error unsubscribing standard events to HA (to switch to UC HA): {:?}",
                self.id, e
            );
        }
        self.subscribe_standard_events_id = None;
        self.subscribed_events = false;
    }

    /// Subscribe to standard HA events
    fn subscribe_standard_events(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        self.subscribe_standard_events_id = Some(self.new_msg_id());
        if let Err(e) = self.send_json(
            json!({
              "id": self.subscribe_standard_events_id.unwrap(),
              "type": "subscribe_events",
              "event_type": "state_changed"
            }),
            ctx,
        ) {
            error!(
                "[{}] Error sending subscribe_events to HA: {:?}",
                self.id, e
            );
            ctx.notify(Close::invalid());
            self.subscribe_standard_events_id = None;
            self.subscribed_events = false;
        }
    }

    /// Subscribe to configuration events handled by UC HA component
    /// This event is raised when the entities list to subscribe to change from HA side
    fn subscribe_uc_configuration(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        // Don't subscribe again to the same event
        if self.subscribe_configure_id.is_some() {
            return;
        }
        self.subscribe_configure_id = Some(self.new_msg_id());
        if let Err(e) = self.send_json(
            json!({
                "id": self.subscribe_configure_id,
                "type": "unfoldedcircle/event/configure/subscribe",
                "data": {
                    "client_id": self.remote_id,
                    "version": Some(APP_VERSION.to_string())
                }
            }),
            ctx,
        ) {
            error!(
                "[{}] Error sending unfoldedcircle/event/configure/subscribe to HA: {:?}",
                self.id, e
            );
            ctx.notify(Close::invalid());
            self.subscribe_configure_id = None;
        }
    }

    /// Unsubscribe to configuration events by UC HA component
    fn unsubscribe_uc_configuration(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        if self.subscribe_configure_id.is_none() {
            return;
        }
        let id = Some(self.new_msg_id());
        if let Err(e) = self.send_json(
            json!({
            "id": id,
            "type": "unfoldedcircle/event/configure/unsubscribe",
            "data": {
                "client_id": self.remote_id,
                "subscription_id": self.subscribe_configure_id
            }
            }),
            ctx,
        ) {
            error!(
                "[{}] Error during unsubscription of UC configure: {:?}",
                self.id, e
            );
        }
        self.subscribe_configure_id = None;
    }

    /// Subscribe to custom events handled by UC HA component
    fn subscribe_uc_events(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        // Don't subscribe again to the same event
        if self.subscribe_uc_events_id.is_some() {
            return;
        }
        self.subscribe_uc_events_id = Some(self.new_msg_id());
        debug!(
            "[{}] Subscribe to unfoldedcircle/event/entities/subscribe events with remote id '{}'",
            self.id, self.remote_id
        );
        if let Err(e) = self.send_json(
            json!({
                "id": self.subscribe_uc_events_id.unwrap(),
                "type": "unfoldedcircle/event/entities/subscribe",
                "data": {
                    "entities": self.subscribed_entities,
                    "client_id": self.remote_id
                }
            }),
            ctx,
        ) {
            error!(
                "[{}] Error sending unfoldedcircle/event/entities/subscribe to HA: {:?}",
                self.id, e
            );
            ctx.notify(Close::invalid());
            self.subscribe_uc_events_id = None;
        }
    }

    /// Unsubscribe to custom events handled by UC HA component
    fn unsubscribe_uc_events(&mut self, ctx: &mut Context<HomeAssistantClient>) {
        //let id = Some(self.new_msg_id());
        if self.subscribe_uc_events_id.is_none() {
            return;
        }
        let id = Some(self.new_msg_id());
        if let Err(e) = self.send_json(
            json!({
            "id": id,
            "type": "unfoldedcircle/event/entities/unsubscribe",
            "data": {
                "client_id": self.remote_id,
                "subscription_id": self.subscribe_uc_events_id
            }
            }),
            ctx,
        ) {
            error!(
                "[{}] Error during unsubscription of HA events: {:?}",
                self.id, e
            );
        }
        self.subscribe_uc_events_id = None;
    }

    /// Check after UC HA component regularly
    fn check_uc_ha_component(
        &mut self,
        ctx: &mut Context<HomeAssistantClient>,
        ha_start_time: Instant,
    ) {
        if let Some(handle) = self.uc_ha_comp_check_handle.take() {
            ctx.cancel_future(handle);
        }

        if !ctx.connected() {
            return;
        }
        if self.uc_ha_component {
            debug!("[{}] UC HA component found", self.id);
            return;
        }

        if let Some(check_duration) = self.uc_ha_component_check_duration.map(|d| d.as_secs()) {
            // Note: Previous Rust versions panicked when the current time was earlier than self. Currently this
            // method returns a Duration of zero in that case. Future versions may reintroduce the panic.
            if ha_start_time.elapsed().as_secs() > check_duration {
                debug!(
                    "[{}] UC HA component not found after {check_duration}s: checking stopped",
                    self.id
                );
                return;
            }
        }

        self.uc_ha_comp_check_handle = Some(ctx.run_later(
            self.uc_ha_component_check_interval,
            move |act, ctx| {
                if act.uc_ha_component {
                    debug!("[{}] UC HA component found", act.id);
                    return;
                }
                debug!("[{}] Check again after UC HA component...", act.id);
                act.send_uc_info_command(ctx);
                act.check_uc_ha_component(ctx, ha_start_time);
            },
        ));
    }

    fn remove_expired_requests(&mut self) {
        self.open_requests
            .retain(|_, req| req.ts.elapsed() < Duration::from_secs(30));
    }

    fn remove_expired_assist_sessions(&mut self) {
        self.assist_sessions.retain(|_, req| {
            // keep session open after the RunEnd event for a few seconds to be able to receive any remaining Error events
            if let Some(end) = req.run_end
                && end.elapsed() > Duration::from_secs(10)
            {
                return false;
            }
            // remove all sessions older than 180 seconds
            req.ts.elapsed() < Duration::from_secs(180)
        });
    }
}

/// Create the WebSocket client configuration from the Home Assistant connection settings.
fn websocket_config(settings: &HomeAssistantSettings) -> Result<WebSocketConfig, ServiceError> {
    let heartbeat = &settings.heartbeat;
    let reconnect = &settings.reconnect;
    let max_size = settings.max_frame_size_kb * 1024;
    // WebSocket ping frames are sent and monitored by the WebSocket client. Otherwise, the
    // client sends Home Assistant API ping messages, see `HomeAssistantClient::heartbeat`.
    let ping_frames = heartbeat.ping_frames && !heartbeat.interval.is_zero();

    let mut builder = WebSocketConfig::builder()
        .connect_on_start(true)
        // total time of a connection attempt, until the WebSocket handshake response
        .connect_timeout(Duration::from_secs(
            settings.request_timeout.max(settings.connection_timeout) as u64,
        ))
        // align frame size to Home Assistant
        .max_frame_size(max_size)
        // Home Assistant sends a message in one frame: the same limit for a message in several
        // frames, instead of the 64 MiB default of the WebSocket client
        .max_message_size(max_size)
        .initial_backoff(reconnect.duration)
        // both delays are set independently: the maximum must not be below the initial delay
        .max_backoff(reconnect.duration_max.max(reconnect.duration))
        .backoff_factor(reconnect.backoff_factor as f64)
        .danger_accept_invalid_certs(
            settings.disable_cert_validation || bool_from_env(ENV_DISABLE_CERT_VERIFICATION),
        )
        .ping_enabled(ping_frames);
    if reconnect.attempts > 0 {
        builder = builder.max_reconnect_attempts(reconnect.attempts);
    }
    if ping_frames {
        // a missing pong is detected with the next ping
        let missed = heartbeat
            .timeout
            .as_secs()
            .div_ceil(heartbeat.interval.as_secs().max(1));
        builder = builder
            .ping_interval(heartbeat.interval)
            .max_missed_pongs(missed.max(1) as u32);
    }
    builder
        .build()
        .map_err(|e| ServiceError::BadRequest(format!("Invalid Home Assistant settings: {e}")))
}

pub fn json_object_from_text_msg(id: &str, txt: &[u8]) -> Result<Value, serde_json::Error> {
    let msg: Value = match serde_json::from_slice(txt) {
        Ok(v) => v,
        Err(e) => {
            warn!("[{}] Error parsing json message: {:?}", id, e);
            return Err(e);
        }
    };

    if !msg.is_object() {
        warn!("[{}] Expected json object but got: {:?}", id, msg);
        return Err(serde_json::Error::custom("expected json object in root"));
    }

    Ok(msg)
}

pub fn cmd_from_str<T: std::str::FromStr + strum::VariantNames>(
    cmd: &str,
) -> Result<T, ServiceError> {
    T::from_str(cmd).map_err(|_| {
        ServiceError::BadRequest(format!(
            "Invalid cmd_id: {cmd}. Valid commands: {}",
            T::VARIANTS.to_vec().join(",")
        ))
    })
}

/// Get a serde_json::Map reference of the params attribute of the provided EntityCommand.
///
/// A BadRequest error is returned if `params` is not set.
pub fn get_required_params(cmd: &EntityCommand) -> Result<&Map<String, Value>, ServiceError> {
    if let Some(params) = cmd.params.as_ref() {
        Ok(params)
    } else {
        Err(ServiceError::BadRequest("Missing params object".into()))
    }
}

/// Check the album art image if it's missing a url scheme.
/// If so, prepend it with the HA server URL to use the media image proxy.
/// See: <https://developers.home-assistant.io/docs/core/entity/media-player/#proxy-album-art-for-media-browser>
pub fn set_album_art_proxy(server: &Url, image: &str) -> Option<String> {
    // let's hope it's only http, https or a local path :-)
    if image.starts_with("http") {
        Some(image.to_string())
    } else if image.starts_with('/') {
        // `url.set_path(value)` doesn't work since the HA path contains query params as well
        // or we'd have to decode `%3F` -> `?` (and maybe other chars as well).
        // Let's try the simple (and dangerous) approach first which also worked in YIO v1
        Some(format!(
            "{}://{}:{}{image}",
            server.scheme(),
            server.host_str().unwrap_or_default(),
            server.port_or_known_default().unwrap_or_default(),
        ))
    } else if image.is_empty() {
        None
    } else {
        error!("Unexpected album art format: '{image}'");
        None
    }
}
