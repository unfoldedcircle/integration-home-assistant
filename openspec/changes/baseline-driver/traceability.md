# Traceability

Where each baseline requirement comes from. Source locations refer to the driver at commit
`f880057` (`main`, 0.20.0 plus the `play_media` fix, `uc_api` 0.27.1 and the conversion of the
media position time). `#n` is an issue and `PR n`
a pull request of this repository; `vX.Y.Z` is the release whose changelog names the behaviour.
"Core-API" is the REST API of the Remote (`unfoldedcircle/core-api`, `UCR-core-openapi.yaml`) and
"Integration API" the API between a Remote and a driver, of the same repository;
"hass-unfoldedcircle" is the Unfolded Circle component for Home Assistant
(`JackJPowell/hass-unfoldedcircle`, `custom_components/unfoldedcircle`), all read on 2026-12-23.
"ucr-ws-client v0.3.0" is the WebSocket client crate of the driver (`unfoldedcircle/ucr-ws-client`,
tag `v0.3.0`).

A requirement with a disposition rests on a quirk, or has a known defect next to it; see
[dispositions.md](dispositions.md).

## driver-configuration

| Requirement | Evidence | Disposition |
|---|---|---|
| An update keeps the configuration | `src/configuration.rs:339-354`; `src/controller/mod.rs:133-141`; the migration comments at `src/configuration.rs:140`, `:148`, `:152` | — |
| The settings of a setup are stored in one file | `src/configuration.rs:33-39`, `:448-467`; `README.md` "Configuration" and "Environment Variables"; `docker/Dockerfile` (the volume); v0.2.0 | — |
| The stored file holds one object with the Home Assistant settings | `src/configuration.rs:441-456`, `:366-369`; `resources/home-assistant.json` | D-DC-9 |
| Stored address and access token | `src/configuration.rs:129-132`, `:211-218`; `src/controller/handler/setup.rs:115-133` | — |
| Stored connection settings | `src/configuration.rs:133-155` | — |
| Stored reconnect settings | `src/configuration.rs:269-280` | — |
| Stored heartbeat settings | `src/configuration.rs:293-308` | — |
| A file of an earlier version is read | `src/configuration.rs:140-154`, `:259-267`, `:298-299`, `:361-369`; the first stored format in commit `32e8cf5` (v0.2.0); the test `user_configuration_of_an_early_version_is_read`, added with the fix of D-DC-1; v0.6.0 (`ping_frames`), v0.7.0 and #47 (`request_timeout`), v0.8.0 and #50 (`disconnect_in_standby`), v0.13.0 and PR 71 (`disable_cert_validation`) | D-DC-2 |
| 100 reconnect attempts are read as no limit | `src/configuration.rs` (`LEGACY_RECONNECT_ATTEMPTS`, `check_cfg_values`) and its tests `reconnect_attempts_of_an_old_default_are_unlimited` and `user_configuration_of_an_early_version_is_read`, in the commit that fixed D-DC-1; v0.5.1 and PR 35 (the default became unlimited) | D-DC-1 |
| A stored value is used as it is stored | `src/configuration.rs:366-369`; defaults changed in v0.5.1 and PR 35 (`reconnect.attempts` 100 to 0) and in v0.7.0 and #47 (`connection_timeout` 3 to 6) | D-DC-1, D-DC-1a |
| Reconnect and heartbeat settings out of range are replaced by the defaults | `src/configuration.rs:383-398`, `:282-291`, `:310-318` | — |
| An address with an HTTP scheme is a WebSocket address | `src/configuration.rs:191-200`, `:245-257`, `:400`; its tests at `:474-520`; `src/controller/handler/setup.rs:673-686` | D-DC-8 |
| A stored file that cannot be used does not stop the driver | `src/configuration.rs:339-354`, `:401-409`; its test at `:522-528` | D-DC-3 |
| The driver needs a setup without an address or a token | `src/controller/mod.rs:133-141`; `src/controller/handler/ha_connection.rs:111-121`; v0.11.0 ("Avoid initial failed Home Assistant login attempt"); `docker/README.md` "Run" | — |
| A setup stores all settings before it ends | `src/controller/handler/setup.rs:113`, `:183-192`; `src/configuration.rs:448-456` | D-DC-4, D-DC-5 |
| A setup whose settings cannot be stored fails | `src/configuration.rs:448-456`; `src/controller/handler/setup.rs:183-186` | — |
| Settings come from several sources in a fixed order | `src/configuration.rs:330-381`; `README.md` "Configuration"; `docker/README.md` "Run" | D-DC-6 |
| Connection data provided by the Remote comes first | `src/configuration.rs:42-45`, `:173-243`; PR 60; v0.11.0; Core-API `POST /auth/external/{system}` (credential files in `UC_TOKENS_HOME`, `{token_id}` and `{token_id}-URL`); hass-unfoldedcircle `const.py` (`UC_HA_TOKEN_ID = "ws-ha-api"`) | D-DC-8 |
| Connection data of the Remote is read for each connection and never stored | `src/configuration.rs:227-242`; `src/controller/handler/ha_connection.rs:111-112`; `src/controller/handler/setup.rs:113-133`, `:213-323` | D-DC-7 |
| The driver declares that it takes connection data from the Remote | `resources/driver.json:3-8`; PR 60; Core-API `GET /auth/external` (the feature `auth.external_tokens`) | D-DR-4 |
| The driver identifier is hass | `resources/driver.json:2`; `src/configuration.rs:415-439`; Core-API `POST /auth/external/{system}` (the system identifier is the driver identifier); hass-unfoldedcircle `const.py` (`UC_HA_SYSTEM = "hass"`, `UC_HA_DRIVER_ID = "hass"`) | — |

## entity-catalog

| Requirement | Evidence | Disposition |
|---|---|---|
| Entities of the supported Home Assistant domains are offered | `src/client/get_states.rs:107-134`, `:152-216`; `src/client/event.rs:53-98`; `README.md` "Supported Home Assistant entities"; v0.9.0 and #23 (remote), v0.15.0 and PR 83 (select), v0.19.0 and PR 119 (number) | — |
| Entities of some other domains are offered as an existing entity type | `src/client/get_states.rs:115-125`; `src/client/event.rs:55-68`; `README.md` "Supported Home Assistant entities"; v0.4.0 (scripts), v0.5.0 and #29 (scenes), #13 and PR 74 (binary sensor), v0.15.0 and PR 83 (input select), v0.19.0 and PR 119 (input number, counter) | — |
| Entities of other domains are not offered | `src/client/get_states.rs:128-134`; `src/client/event.rs:94-97`; #96, #146 | D-EC-1 |
| The entity identifier is the Home Assistant entity identifier | `src/client/get_states.rs:101-105`; `src/client/entity/switch.rs:37-42`, `:45-72` (the same in every file of `src/client/entity/`) | — |
| The name of an entity is its friendly name in Home Assistant | `src/client/entity/switch.rs:50-51`, `button.rs:17-18`, `climate.rs:89-90`, `cover.rs:74-75`, `light.rs:147-148`, `media_player.rs:124-125`, `number.rs:348-349`, `remote.rs:36-37`, `select.rs:78-79`, `sensor.rs:226-227`; the tests `cover.rs:154`, `light.rs:413`, `sensor.rs:425` | D-EC-3 |
| An offered entity carries what its entity type defines, and no area or device | `src/client/entity/switch.rs:60-72` (the same in every file of `src/client/entity/`); #2 | D-EC-2 |
| An entity that cannot be converted is left out | `src/client/get_states.rs:107-114`, `:141-150`, `:218-224`; `src/client/event.rs:216-225` | — |
| An entity that is unavailable in Home Assistant is offered | `src/client/get_states.rs:136-140` (no filter on the state); `src/client/event.rs:209-225` | — |
| Home Assistant Assist is offered as one voice assistant entity | `src/client/get_entities.rs:29-56`, `:100-184` (the identifier at `:162`); `src/client/get_states.rs:30-57`; `src/client/mod.rs:386-387`; v0.14.0 and PR 78; #79 | D-EC-4 |
| The available entities are read from Home Assistant for each request | `src/controller/handler/r2_request.rs:207-222`; `src/client/get_entities.rs:57-96`; `src/client/mod.rs:374-402`; `src/controller/handler/ha_event.rs:160-186` | D-EC-5, D-EC-6, D-EC-8, D-EC-9, D-EC-15 |
| The Home Assistant component decides which entities a Remote is offered | `src/client/get_entities.rs:64-84`; v0.12.0 and PR 62; #84; hass-unfoldedcircle `websocket.py` (`ws_get_states`) | — |
| A list of entities sent by the Home Assistant component is given once | `src/client/mod.rs:495-539`; `src/controller/handler/ha_event.rs:215-232`; `src/controller/handler/r2_request.rs:140-159`; v0.10.0 and PR 58; v0.18.0 and PR 100 (the list was sent twice) | D-EC-10 |
| The entity states are read from Home Assistant for each request | `src/controller/handler/r2_request.rs:160-163`, `:180-206`; `src/client/get_states.rs:24-90`; `src/controller/handler/ha_event.rs:187-209`; Integration API `get_entity_states` | D-EC-5, D-EC-7, D-EC-8, D-EC-9 |
| An answer goes to the Remotes that wait for it and are awake | `src/controller/handler/ha_event.rs:165-170`, `:187` | D-EC-8, D-EC-13 |
| The driver keeps the subscribed entities of each Remote | `src/controller/handler/ha_event.rs:234-281`; `src/controller/mod.rs:64-90`; `src/controller/handler/r2_connection.rs:34-40` | D-EC-13 |
| With the Home Assistant component only the subscribed entities are followed | `src/client/subscribed_entities.rs:12-27`; `src/client/mod.rs:319-333`, `:723-751`; `src/controller/handler/ha_connection.rs:151-163`; v0.10.0 and PR 58 | D-EC-13 |
| Without the Home Assistant component all entities are followed | `src/client/mod.rs:305-311`, `:649-667` | D-EC-15 |
| A change is reported to the Remotes that are awake | `src/controller/handler/ha_event.rs:23-37`; `src/controller/mod.rs:174-185`; `src/client/event.rs:32-107`; `src/controller/handler/r2_event.rs:38-50`; v0.18.0 and PR 100 (events are not dropped); #5 | D-EC-11, D-EC-12 |
| A Remote is named by its host name | `src/controller/handler/r2_connection.rs:20-29`; `src/controller/handler/r2_response.rs:20-39`; `src/client/set_remote_id.rs:12-23`; `src/client/mod.rs:682`, `:739`; `src/client/get_states.rs:72-75`; v0.10.0 and PR 58 | D-EC-13 |
| An entity that is removed or renamed in Home Assistant is not reported | `src/client/model.rs:100-110` (an event without a new state is not read); `src/client/mod.rs:487-493`; `src/client/event.rs:114-123` | D-EC-14 |
| Without a connection to Home Assistant, entity requests are answered as unavailable | `src/controller/handler/r2_request.rs:127-134`, `:200-205`, `:217-222`; `src/server/ws/connection.rs:462-465`; v0.18.0 and PR 100 | D-EC-16 |

## driver-setup

| Requirement | Evidence | Disposition |
|---|---|---|
| The driver metadata declares the introduction page | `resources/driver.json:26-62`; `src/controller/handler/r2_request.rs:78-80`; PR 15; v0.2.0 | D-DS-6 |
| The texts of the setup are sent in the languages the driver has | `resources/driver.json:27-31`, `:35-38`, `:41-45`, `:51-55`; `src/controller/handler/setup.rs:211`, `:222-226`, `:298-300`, `:310-312`, `:341`, `:350-353`, `:458-460`, `:514-518`; `:56-92` (the language of the request is not read) | D-DS-7 |
| A setup starts when no other setup runs | `src/controller/mod.rs:31-62` (the modes and what starts a setup); `src/controller/handler/setup.rs:53-93`; `src/controller/handler/r2_request.rs:94-104`; #36; v0.6.0 | D-DS-8 |
| A second setup while one runs is rejected | `src/controller/mod.rs:43-55`; `src/controller/handler/setup.rs:59-66`; `src/server/ws/connection.rs:453-477` | D-DS-10 |
| A setup disconnects from Home Assistant | `src/controller/handler/setup.rs:72-73`; `src/controller/handler/ha_connection.rs:78-90`, `:95-102`; v0.18.0 (a connection attempt in flight is ended too) | — |
| The checkbox expert chooses the page of the setup | `src/controller/handler/setup.rs:75-88`; `resources/driver.json:49-61`; v0.2.0 | D-DS-3, D-DS-6 |
| The address page asks for the address and the token | `src/controller/handler/setup.rs:264-323`; `src/configuration.rs:22`; #36 | — |
| The address page has no fields when the Remote provides the connection data | `src/controller/handler/setup.rs:213-263`; `src/configuration.rs:177-179`; PR 60, PR 61; v0.11.0 | — |
| The expert page offers the connection settings | `src/controller/handler/setup.rs:333-532`; v0.2.0; v0.8.0 and #50 (`disconnect_in_standby`); v0.7.0 and #47 (`request_timeout`); v0.13.0 and PR 71 (`disable_cert_validation`) | D-DS-3 |
| Fields of the expert page for timeouts, frame size and switches | `src/controller/handler/setup.rs:355-411`, `:500-524` | D-DS-5 |
| Fields of the expert page for reconnecting and the heartbeat | `src/controller/handler/setup.rs:412-499` | D-DS-5 |
| An entered address is completed to a WebSocket address | `src/controller/handler/setup.rs:652-698`; its tests at `:723-771`; v0.13.0 and PR 73 | D-DS-13 |
| An address that cannot be used is rejected | `src/controller/handler/setup.rs:115-120`, `:652-686`; its tests at `:713-721`, `:773-777`; `src/errors.rs:98-102`; `src/server/ws/connection.rs:460-461` | D-DS-4 |
| The token is required once and can stay empty afterwards | `src/controller/handler/setup.rs:122-133`; #36; v0.6.0 | D-DS-3, D-DS-4 |
| The values of the expert page are taken with the setup | `src/controller/handler/setup.rs:135-178`, `:647-649` | D-DS-5 |
| Only input values in answer to a page are accepted | `src/controller/handler/setup.rs:104-108`, `:114`, `:179-181`; `src/controller/mod.rs:50-55`; `src/controller/handler/r2_request.rs:105-113` | D-DS-4, D-DS-12 |
| A setup ends successfully once the settings are stored | `src/controller/handler/setup.rs:183-195`, `:538-595`; `src/controller/mod.rs:43-49`; #43; v0.7.0 | D-DS-1, D-DS-2, D-DS-3, D-DS-14 |
| A setup has a time limit | `src/configuration.rs:24-31`; `src/controller/mod.rs:230-299`; `src/controller/handler/setup.rs:606-614`, `:563-579`; `README.md` "Environment Variables"; PR 98; v0.17.0 | D-DS-8 |
| An aborted first setup leaves the driver in need of a setup | `src/controller/handler/r2_event.rs:51-56`; `src/controller/handler/setup.rs:615-639`; `src/controller/mod.rs:31-62` | D-DS-9, D-DS-10 |
| An aborted reconfiguration continues with the settings in effect | `src/controller/handler/setup.rs:68-70`, `:621-634`; #36 | D-DS-9 |
| A driver that needs a setup refuses other requests | `src/controller/handler/r2_request.rs:61-89`, `:94-125`; `src/controller/mod.rs:37-42`; `src/server/ws/connection.rs:470-472` | D-DS-11 |
| A driver that needs a setup connects once it has connection data | `src/controller/mod.rs:31-36`, `:133-144`; `src/controller/handler/r2_event.rs:26-31`; `src/controller/handler/ha_connection.rs:28-34`, `:95-121`; PR 60, PR 61; v0.11.0 ("Avoid initial failed Home Assistant login attempt") | — |

## home-assistant-connection

"HA WebSocket API" is the page "WebSocket API" of the Home Assistant developer documentation;
"HA core" is the source of Home Assistant (`home-assistant/core`), read on 2026-12-23.

| Requirement | Evidence | Disposition |
|---|---|---|
| The driver talks to Home Assistant over one WebSocket connection | `src/client/mod.rs:151-167`, `:565-603`; `src/controller/handler/ha_connection.rs:104-109`, `:128-135`; `README.md` "Network requirements"; v0.2.0 (TLS client); v0.20.0 and PR 137 | — |
| The certificate of the server is validated unless that is switched off | `src/client/mod.rs:866-868`; `Cargo.toml:51` (the verifier of the system); `src/configuration.rs:151-154`, `:72-73`; `README.md` "Network requirements" and "Environment Variables"; v0.13.0, PR 71 and PR 73; also `src/client/mod.rs:866-868`; `src/configuration.rs:72-73`, `:151-154`; `src/util/env.rs:12-16`; `Cargo.toml:51` (the feature `rustls-platform-verifier`); ucr-ws-client v0.3.0 `src/config.rs:188-202`; `README.md` "Network requirements" and "Environment Variables"; PR 71, PR 73; v0.13.0 | — |
| A message is limited to the configured maximum frame size | `src/client/mod.rs:846`, `:857-861`; `tests/ha_connection.rs:432-459`; `README.md` "Home Assistant requirements"; also `src/client/mod.rs:846`, `:857-861`; ucr-ws-client v0.3.0 `src/config.rs:150-169`; `tests/ha_connection.rs` `fragmented_message_within_the_size_limit_is_accepted`, `fragmented_message_above_the_size_limit_drops_the_connection`; `README.md` "Home Assistant requirements" | — |
| The driver authenticates with the access token | `src/client/mod.rs:416-424`; `tests/ha_connection.rs:309-320`; HA WebSocket API "Authentication phase" | — |
| A rejected token is not tried again | `src/client/mod.rs:425-441`; `src/client/ws_handler.rs:196-204`; `tests/ha_connection.rs:400-413`; v0.18.0 and PR 100 | — |
| Requests are numbered from 1 on each connection | `src/client/mod.rs:218-221`; `src/client/ws_handler.rs:99-100`, `:156-182`; `tests/ha_connection.rs:335-352`; HA WebSocket API "Message format" | D-HA-1 |
| An answer is matched by its identifier | `src/client/mod.rs:277-285`, `:294-299`, `:403-414`, `:468-469` | D-HA-4 |
| A message the driver cannot read ends the connection | `src/client/mod.rs:267-273`, `:559-563`, `:888-903`; `src/client/messages.rs:210-227`; `tests/ha_connection.rs:415-430` | — |
| A connection the driver ends on purpose is closed normally | `src/client/messages.rs:199-208`, `:229-236`; `src/client/ws_handler.rs:185-205`; `src/client/mod.rs:240-249`; `tests/ha_connection.rs:461-483` | — |
| The driver asks for the Home Assistant component after the authentication | `src/client/mod.rs:442-467`, `:605-625`, `:300-333`; `src/client/ws_handler.rs:165-166`; v0.10.0 and PR 58; hass-unfoldedcircle `websocket.py` (`ws_get_info`) | D-HA-8 |
| A component that becomes available later is found | `src/client/mod.rs:208-209`, `:779-821`; `src/client/get_states.rs:64`; `src/client/get_entities.rs:63`; PR 58 | D-HA-1, D-HA-3 |
| Without the component the driver subscribes to all state changes | `src/client/mod.rs:305-311`, `:363-373`, `:648-667`; `tests/ha_connection.rs:309-320`; HA WebSocket API "Subscribe to events" | — |
| The own subscription ends when the component is found later | `src/client/mod.rs:321-333`, `:627-646`; HA WebSocket API "Unsubscribing from events" | — |
| A state change is read from the event of a subscription | `src/client/mod.rs:479-494`, `:550-556`; `src/client/model.rs:90-110`; `src/client/event.rs:32-51`; hass-unfoldedcircle `websocket.py` (`subscribe_entities_events`, `ws_subscribe_entities_event`); PR 141 (`time_fired`) | D-HA-5 |
| Without the component the driver asks for all states | `src/client/get_states.rs:80-87`; `src/client/get_entities.rs:85-93`; `src/client/get_states.rs:100-150`; `src/client/mod.rs:374-402`; HA WebSocket API "Fetching states" | D-HA-1 |
| With the component the driver subscribes to the entities of the Remote | `src/client/mod.rs:331-333`, `:346-362`, `:722-751`; `src/client/mod.rs:481-494`; v0.10.0 and PR 58; hass-unfoldedcircle `websocket.py` (`ws_subscribe_entities_event`, `subscribe_entities_events`) | D-HA-2, D-HA-5 |
| A changed subscription replaces the one before | `src/client/subscribed_entities.rs:12-27`; `src/client/mod.rs:753-777`; hass-unfoldedcircle `websocket.py` (`ws_unsubscribe_entities_event`) | D-HA-2, D-HA-7 |
| With the component the driver subscribes to the entities configured in Home Assistant | `src/client/mod.rs:326-329`, `:334-345`, `:495-539`, `:669-695`; v0.10.0 and PR 58; hass-unfoldedcircle `websocket.py` (`ws_configure_event`, `configure_entities_events`, `send_configuration_to_remote`) and `config_flow.py` (the states that are sent) | D-HA-2 |
| The configuration subscription is renewed for a name and with each subscription change | `src/client/set_remote_id.rs:12-23`; `src/client/subscribed_entities.rs:21-24`; `src/client/mod.rs:697-720`; `src/controller/handler/r2_response.rs:20-38`; `src/controller/handler/ha_connection.rs:152-163`; hass-unfoldedcircle `websocket.py` (`ws_configure_unsubscribe_event`) | D-HA-7 |
| With the component the driver asks the component for states | `src/client/get_states.rs:66-79`; `src/client/get_entities.rs:64-84`; `src/client/mod.rs:374-402`; v0.12.0 and PR 62; hass-unfoldedcircle `websocket.py` (`ws_get_states`) | D-HA-1, D-HA-6 |
| The name of the Remote is sent as client_id | `src/client/mod.rs:207`, `:682`, `:708`, `:739`, `:765`; `src/client/get_states.rs:26`, `:74`; `src/client/get_entities.rs:25`, `:79`; `src/controller/handler/r2_response.rs:20-38` | D-HA-7 |
| A command is sent as a service call that is not waited for | `src/client/service/mod.rs:42-46`, `:95-108`, `:118-119`; `src/client/model.rs:73-88`; `src/client/service/switch.rs:12-22`; HA WebSocket API "Calling a service action" | D-HA-4 |
| The heartbeat is an API ping or a WebSocket ping frame | `src/client/mod.rs:226-260`, `:468`, `:847-849`, `:869`, `:873-882`; `tests/ha_connection.rs:524-539`, `:561-578`; v0.6.0; HA WebSocket API "Pings and pongs" | — |
| The driver reads how sensors are displayed | `src/client/mod.rs:461-463`; `src/client/get_states.rs:42-45`; `src/client/get_entities.rs:43-45`; `src/client/entity_registry.rs:23-38`, `:129-164`; `src/client/translations.rs:115-134`, `:168-205`; `src/client/mod.rs:191`; v0.19.0, #85 and PR 120; v0.19.1 and PR 126 | — |
| Requests for sensor display are best effort | `src/client/entity_registry.rs:48-87`, `:126-142`, `:166-188` | — |
| Voice uses the Assist pipeline requests and binary audio | `src/client/assist/call_pipeline.rs:20-76`, `:97-126`; `src/client/assist/mod.rs:14-41`; `src/client/model.rs:301-316`; `src/client/mod.rs:540-549`, `:591-603`; `src/client/event.rs:151-153`; v0.14.0 and PR 78 | — |
| Media is browsed and searched with the requests of the media player | `src/client/media_player_browsing.rs:26`, `:42-92`, `:101-135`, `:163-173`; v0.18.0 and PR 100 (the time limit); v0.20.0 and PR 139 | — |
| Message tracing does not show the access token | `src/client/mod.rs:170`, `:201-202`, `:263-265`, `:573-580`, `:592-596`; `src/configuration.rs:53-60`; `README.md` "Environment Variables" | — |

## connection-lifecycle

"ucr-ws-client v0.3.0" is the WebSocket client crate the driver uses for the connection
(`unfoldedcircle/ucr-ws-client`, tag `v0.3.0`, there named `actix-ws-client`). A name in
`tests/ha_connection.rs` is a test of that file.

| Requirement | Evidence | Disposition |
|---|---|---|
| The driver connects when a Remote asks for it | `src/controller/mod.rs:144` (the state at start); `src/controller/handler/r2_event.rs:26-34`; `src/controller/handler/ha_connection.rs:92-169`; `src/controller/handler/setup.rs:556-561`, `:621-634`; `tests/ha_connection.rs` `connect_authenticates_and_reports_connected`; #43; v0.7.0 | D-CL-4 |
| There is one connection at a time | `src/controller/handler/ha_connection.rs:104-109`; `tests/ha_connection.rs` `second_connect_request_does_not_open_a_second_connection`; #39, PR 100; v0.18.0; v0.6.0 | — |
| A connect request is answered with the device state | `src/controller/handler/r2_event.rs:26-34`; `src/controller/mod.rs:194-204` | D-CL-1 |
| A connection uses the address, the token and the settings of its start | `src/controller/handler/ha_connection.rs:111-135`; `src/client/mod.rs:151-216`, `:843-886`; `src/controller/handler/setup.rs:185-186`; PR 73; v0.13.0 | D-CL-12 |
| A connection attempt is limited in time | `src/client/mod.rs:853-856`; `src/configuration.rs:133-142`; ucr-ws-client v0.3.0 `src/config.rs:61-65`; #47, PR 48; v0.7.0 | D-CL-13 |
| The driver is connected once it is authenticated and gets entity changes | `src/client/mod.rs:416-467`, `:300-317`, `:363-373`; `src/client/messages.rs:138-149`; `src/controller/handler/ha_connection.rs:40-43`; `src/controller/handler/r2_request.rs:127-134`; `tests/ha_connection.rs` `connect_authenticates_and_reports_connected`; PR 100; v0.18.0 | D-CL-2 |
| The device state mirrors the connection to Home Assistant | `src/controller/mod.rs:144`; `src/controller/handler/ha_connection.rs:28-65`, `:78-82`, `:136-143`; `src/controller/handler/setup.rs:72-73`; `tests/ha_connection.rs` (every test observes the device states) | D-CL-1, D-CL-14 |
| The device state is sent to the Remotes that are awake | `src/controller/mod.rs:174-185`, `:194-224`; `src/controller/handler/r2_connection.rs:11-18`; `src/controller/handler/r2_request.rs:81-85` | D-CL-1, D-CL-2, D-CL-3 |
| A lost connection is made again | `src/client/ws_handler.rs:120-134`; `src/controller/handler/ha_connection.rs:44-50`; ucr-ws-client v0.3.0 `src/core/mod.rs:307-321`, `:325-346`; `tests/ha_connection.rs` `lost_connection_is_reconnected_with_a_new_session`; #39, PR 100; v0.18.0 | — |
| A failed connection attempt is repeated | `src/client/ws_handler.rs:135-138`; ucr-ws-client v0.3.0 `src/core/mod.rs:283-293`; `tests/ha_connection.rs` `unreachable_server_is_retried_until_it_is_back` | — |
| The reconnect delay grows from the initial to the maximum delay | `src/client/mod.rs:852`, `:862-865`; ucr-ws-client v0.3.0 `src/core/backoff.rs:16-47`, `src/core/mod.rs:454-477`; `tests/ha_connection.rs` `reconnect_delay_above_its_maximum_still_connects` | D-CL-7 |
| The reconnect delay starts over after a connection that lasted | ucr-ws-client v0.3.0 `src/config.rs:111-119`, `src/core/mod.rs:415-425`, `:164-170`; `src/controller/handler/ha_connection.rs:128-135` (a new client for every connection that is started); PR 137; v0.20.0 | D-CL-7 |
| The driver gives up after the configured number of retries | `src/client/mod.rs:870-872`; `src/client/ws_handler.rs:139-145`; `src/client/actor.rs:19-27`; `src/controller/handler/ha_connection.rs:51-64`; ucr-ws-client v0.3.0 `src/core/mod.rs:459-468`; `tests/ha_connection.rs` `reconnect_attempt_limit_ends_in_error_state`; PR 35; v0.5.1 | D-CL-8 |
| A rejected access token is not tried again | `src/client/mod.rs:425-441`; `src/controller/handler/ha_connection.rs:35-39`; `tests/ha_connection.rs` `invalid_token_ends_in_error_state_without_reconnecting` | D-CL-1, D-CL-10 |
| A connection the driver cannot use is closed and made again | `src/client/mod.rs:267-273`, `:363-378`, `:559-563`; `src/client/messages.rs:210-227`; `src/client/ws_handler.rs:185-195`; ucr-ws-client v0.3.0 `src/core/mod.rs:217-229`; `tests/ha_connection.rs` `invalid_message_closes_the_session_and_reconnects`; v0.7.0 ("Immediately close HA WS connection in case of a protocol error"); `tests/ha_connection.rs` `fragmented_message_above_the_size_limit_drops_the_connection` | D-CL-11 |
| A disconnect request closes the connection for good | `src/controller/handler/r2_event.rs:35-37`; `src/controller/handler/ha_connection.rs:69-90`; `src/client/messages.rs:199-208`; `src/client/ws_handler.rs:196-204`; ucr-ws-client v0.3.0 `src/core/mod.rs:181-211`; `tests/ha_connection.rs` `disconnect_request_closes_the_connection_for_good`, `disconnect_request_stops_a_running_reconnection`; PR 100; v0.18.0 | — |
| Standby disconnects and wake-up connects when the setting says so | `src/controller/handler/r2_event.rs:38-50`; `src/configuration.rs:146-150`, `:262-264`; `tests/ha_connection.rs` `standby_disconnects_and_wakeup_reconnects`; #50, PR 51; v0.8.0 | D-CL-4, D-CL-9 |
| Without the setting the connection stays through standby | `src/controller/handler/r2_event.rs:38-50`; `src/controller/mod.rs:174-179` | D-CL-3, D-CL-5 |
| The connection does not depend on a connected Remote | `src/controller/handler/r2_connection.rs:34-39` | D-CL-4 |
| The heartbeat uses ping messages of Home Assistant by default | `src/client/mod.rs:223-260`, `:468`; `src/client/ws_handler.rs:99-103`; `src/client/messages.rs:229-236`; `tests/ha_connection.rs` `api_heartbeat_pings_are_sent_and_keep_the_connection`, `unanswered_api_heartbeat_reconnects`; PR 38; v0.6.0 | D-CL-15 |
| The heartbeat can use WebSocket ping frames | `src/client/mod.rs:847-849`, `:869`, `:873-882`; ucr-ws-client v0.3.0 `src/core/keepalive.rs:36-52`, `src/core/mod.rs:348-365`; `tests/ha_connection.rs` `ping_frame_heartbeat_keeps_the_connection_without_api_pings` | D-CL-15 |
| An interval of 0 switches the heartbeat off | `src/client/mod.rs:227-230`, `:849`, `:869` | D-CL-16 |
| Defaults of the connection settings | `src/configuration.rs:157-171`, `:259-267`, `:282-291`, `:310-318` | D-CL-7, D-CL-8 |
| What waits for Home Assistant ends with the connection | `src/client/ws_handler.rs:99-100`, `:128-129`, `:150-182`; `src/controller/handler/ha_connection.rs:145-164` | D-CL-17 |
| The clock difference to Home Assistant outlives a connection | `src/controller/mod.rs:115-117`, `:148`; `src/controller/handler/ha_connection.rs:134`; `src/client/clock.rs:23-26`; `src/client/get_states.rs:164-170`; PR 141 | — |

## switch-entity

| Requirement | Evidence | Disposition |
|---|---|---|
| A switch is offered with the feature toggle | `src/client/entity/switch.rs:45-73` (the feature at `:68`, no options at `:70`); `src/client/get_states.rs:154`; `README.md` "Supported Home Assistant entities"; Integration API `doc/entities/entity_switch.md` (features) | D-SW-2 |
| The device class of a switch is outlet or switch | `src/client/entity/switch.rs:52-56`; Integration API `doc/entities/entity_switch.md` (device classes) | — |
| The state of a switch is the Home Assistant state in upper case | `src/client/entity/switch.rs:15-26`; `src/client/event.rs:216-226`; `src/client/get_states.rs:218-224` (an entity that cannot be converted) | — |
| A changed state of a switch is reported | `src/client/event.rs:55`, `:98-104`; `src/client/entity/switch.rs:28-43`; `src/client/mod.rs:487-493` (a change that cannot be converted is logged) | D-SW-3 |
| The commands of a switch call the on, off and toggle services | `src/client/service/switch.rs:12-22`; `src/client/service/mod.rs:43-46`, `:53`, `:96-105` (the domain of the entity identifier); HA core `homeassistant/core.py` (`ServiceRegistry.async_call` looks a service up in lower case when the name as sent is not found) | D-SW-1 |
| Another command for a switch is rejected | `src/client/service/switch.rs:13`; `src/client/mod.rs:905-914`; `src/controller/handler/r2_request.rs:277-281`; `src/server/ws/connection.rs:461` | — |

## button-entity

| Requirement | Evidence | Disposition |
|---|---|---|
| A button is offered without features, device class and options | `src/client/entity/button.rs:12-41` (`:32`, `:36`, `:38`); `src/client/get_states.rs:115-125`, `:153`; `README.md` "Supported Home Assistant entities" (the domains mapped to a button); Integration API `doc/entities/entity_button.md`; v0.4.0 and PR 20 (scripts), v0.5.0, #29 and PR 32 (scenes) | D-BT-3 |
| A button is available unless Home Assistant says it is unavailable | `src/client/entity/button.rs:20-26`; its test `convert_button_sets_state_attribute`; v0.19.2 and PR 129 | — |
| No change is reported for a button | `src/client/event.rs:56-59`; Integration API `doc/entities/entity_button.md` ("Events: None") | D-BT-1 |
| Push presses a button or an input button | `src/client/service/button.rs:12-27` (`:19`); its test `other_entities_use_press_service`; `src/client/service/mod.rs:43-46`, `:52`, `:96-105` | D-BT-4 |
| Push activates a scene | `src/client/service/button.rs:18`; its tests `scene_entities_use_turn_on_service`, `scene_entity_with_multiple_dots_uses_turn_on`; v0.5.0, #29 and PR 32 | — |
| Push runs a script by the service of its name | `src/client/service/button.rs:17`; its test `script_entities_use_script_name_as_service`; v0.4.0 and PR 20; #19 | D-BT-2 |
| Another command for a button is rejected | `src/client/service/button.rs:13`; its tests `invalid_command_returns_error`, `push_command_is_case_sensitive`; `src/client/mod.rs:905-914`; `src/server/ws/connection.rs:461` | — |

## light-entity

"Integration API light" is the document `doc/entities/entity_light.md` of `unfoldedcircle/core-api`.
"HA core" is the source of Home Assistant (`home-assistant/core`, branch `dev`), read on 2026-12-23.

| Requirement | Evidence | Disposition |
|---|---|---|
| The features of a light follow its supported colour modes | `src/client/entity/light.rs:150-185`, `:200`; its tests `convert_light_entity_with_brightness_only`, `convert_light_entity_with_color_temperature`, `convert_light_entity_with_color_modes`, `convert_light_entity_with_all_color_modes`, `convert_light_entity_no_color_modes`, `convert_light_entity_empty_color_modes`, `convert_light_entity_invalid_color_modes`, `convert_light_entity_mixed_brightness_and_color`; Integration API light, "Features" | D-LT-5 |
| A light has no device class and no options | `src/client/entity/light.rs:187`, `:192-204`; its test `convert_light_entity_structure`; Integration API light, "Options"; #8 | D-LT-3 |
| The state of a light is its state in Home Assistant | `src/client/entity/light.rs:22-24`; `src/client/event.rs:216-226`; the test `convert_light_entity_all_states` | — |
| The brightness is the brightness of Home Assistant | `src/client/entity/light.rs:26-33`; the test `convert_light_entity_with_brightness_attribute` | — |
| Hue and saturation are taken from the colour of Home Assistant | `src/client/entity/light.rs:60-77`, `:222-250`; the test `convert_light_entity_with_color_attributes`; v0.7.0, #7 and PR 45 | D-LT-8 |
| Without hs_color the colour is converted from xy or rgb | `src/client/entity/light.rs:64-77`, `:265-289`, `:304-329`; `src/util/color.rs:25-108`, `:196-226`; the tests `test_color_xy_to_hs` and `test_color_rgb_to_hsv` in `src/util/color.rs`; v0.7.0, #7 and PR 45 | D-LT-8 |
| The colour temperature is a percentage of the range of the light | At commit `969f316` (PR 159): `src/client/entity/light.rs:40-49`, `:104-187`; its tests `color_temp_kelvin_to_percent_returns_scaled_values`, `color_temp_kelvin_to_percent_limits_a_value_outside_the_range`, `convert_light_entity_with_color_temp_attributes`, `convert_light_entity_which_is_off_has_no_color_temperature`; Integration API light entity (`color_temperature`: 0 coldest, 100 warmest); a Home Assistant 2026.12.2 server on 2026-12-23 | D-LT-1 |
| A light without a range has the range from 2000 to 6535 kelvin | At commit `969f316` (PR 159): `src/client/entity/light.rs:114-144`; `src/client/service/light.rs:38-42`; its tests `color_temp_range_is_read_from_the_light_attributes`, `convert_light_entity_without_a_color_temp_range_uses_the_default_range`, `color_temperature_of_a_light_without_a_known_range_uses_the_default_range`; HA core `homeassistant/components/light/const.py` (`DEFAULT_MIN_KELVIN`, `DEFAULT_MAX_KELVIN`) | D-LT-9 |
| Other colour modes give no colour | `src/client/entity/light.rs:36-39`, `:78-90` | D-LT-5 |
| A change of a light is reported with its state and attributes | `src/client/event.rs:53-54`, `:100-104`; `src/client/entity/light.rs:96-111`, `:189-190`; `src/client/get_states.rs:157` | D-LT-10 |
| A light with values that cannot be converted is not offered and not reported | `src/client/event.rs:216-226`; `src/client/entity/light.rs:118-123`, `:227-240`, `:270-274`, `:309-313`; `src/client/get_states.rs:218-224`; `src/client/mod.rs:489-493`; the test `color_temp_mired_to_percent_with_invalid_min_max_mireds_returns_err` | D-LT-9 |
| The command on calls turn_on | `src/client/service/light.rs:16-18`, `:41`; `src/client/service/mod.rs:43-46`, `:56`, `:95-108`; `src/client/model.rs:74-83`; Integration API light, "Commands" | D-LT-6, D-LT-11 |
| The brightness of the command on is passed on | `src/client/service/light.rs:19-23` | D-LT-6 |
| The colour of the command on is sent as hs_color | `src/client/service/light.rs:34-39` | D-LT-6, D-LT-8 |
| The colour temperature of the command on is sent in kelvin | At commit `969f316` (PR 159): `src/client/service/light.rs:20-46`; `src/client/service/mod.rs:56-61`; `src/client/event.rs:53-58`, `:114-131`; `src/client/get_states.rs:159-162`; its tests `color_temperature_is_set_in_kelvin_within_the_range_of_the_light`, `color_temperature_above_100_percent_returns_err`, `brightness_and_color_temperature_are_set_with_one_call`; #9; a Home Assistant 2026.12.2 server on 2026-12-23 | D-LT-1, D-LT-2, D-LT-6 |
| The command off calls turn_off | `src/client/service/light.rs:43`; `src/client/model.rs:80-81` | — |
| The command toggle calls the toggle service | `src/client/service/light.rs:44`; HA core `homeassistant/core.py` (`ServiceRegistry.async_call` looks a service up in lower case when it is not found as given) | D-LT-7 |
| Another command is rejected | `src/client/service/light.rs:13`; `src/client/mod.rs:905-914`; `src/server/ws/connection.rs:460-461` | — |

## cover-entity

| Requirement | Evidence | Disposition |
|---|---|---|
| A Home Assistant cover is offered as a cover without options | `src/client/entity/cover.rs:69-120` (no options at `:117`); `src/client/get_states.rs:156`; its tests `convert_cover_entity_basic`, `convert_cover_entity_structure`; `README.md` "Supported Home Assistant entities" | — |
| The features of a cover follow what the Home Assistant cover supports | `src/client/entity/cover.rs:14-22`, `:84-102`; its tests `convert_cover_entity_with_open_feature`, `…_close_feature`, `…_stop_feature`, `…_position_feature`, `…_all_features`, `…_partial_features`, `convert_cover_entity_no_features`, `…_missing_supported_features`, `…_invalid_supported_features`; Integration API `doc/entities/entity_cover.md` (features); #6 | D-CV-1 |
| The device class of a cover is taken over for seven classes | `src/client/entity/cover.rs:76-82`; its tests `convert_cover_entity_with_supported_device_classes`, `convert_cover_entity_with_unsupported_device_classes`; Integration API `doc/entities/entity_cover.md` (device classes) | D-CV-2 |
| The state of a cover is the Home Assistant state in upper case | `src/client/entity/cover.rs:31-35`; `src/client/event.rs:216-226`; its test `convert_cover_entity_all_states` | D-CV-4 |
| The position of a cover is the current position of Home Assistant | `src/client/entity/cover.rs:38-40`; its tests `convert_cover_entity_with_position_attributes`, `convert_cover_entity_with_invalid_position_attributes`; Integration API `doc/entities/entity_cover.md` (attributes: 0 closed, 100 open) | — |
| The tilt position of a cover is reported | `src/client/entity/cover.rs:41-46`; its tests `convert_cover_entity_with_tilt_position_attributes`, `convert_cover_entity_with_both_position_attributes`, `convert_cover_entity_with_invalid_position_attributes` | D-CV-5 |
| A change of a cover is reported with its state and positions | `src/client/event.rs:60`, `:98-104`; `src/client/entity/cover.rs:52-67`; `src/client/mod.rs:487-493` | D-SW-3 |
| Open, close and stop call the cover services | `src/client/service/cover.rs:16-18`; its test `simple_commands_return_proper_service_call`; `src/client/service/mod.rs:43-46`, `:55`, `:96-105` | — |
| The position command sets the position of the cover | `src/client/service/cover.rs:19-27`; its test `position_cmd_with_valid_position_returns_proper_request` | D-CV-3 |
| Another command for a cover is rejected | `src/client/service/cover.rs:13`, `:27`; its test `invalid_command_returns_error`; `src/client/mod.rs:905-914`; `src/server/ws/connection.rs:461`; #6; `README.md` "Supported Home Assistant entities" ("Tilt features are planned, but not yet supported") | D-CV-1 |

## climate-entity

"Integration API climate entity" is `doc/entities/entity_climate.md` of `unfoldedcircle/core-api`, read on 2026-12-23.

| Requirement | Evidence | Disposition |
|---|---|---|
| A climate entity is offered whatever its state is | `src/client/get_states.rs:155`; `src/client/entity/climate.rs:27-65` (no state is an error), `:84-165` (`:152`, `:156`, `:158-162`); the tests `convert_climate_entity_basic`, `convert_climate_entity_all_states`, `convert_climate_entity_no_options`, `convert_climate_entity_structure`; `README.md` "Supported Home Assistant entities"; v0.1.0 (commit `a3020b5`) | D-CM-8 |
| The modes of the Home Assistant entity give the features on_off, heat and cool | `src/client/entity/climate.rs:99-113`; the tests `convert_climate_entity_hvac_mode_features`, `convert_climate_entity_all_hvac_modes`, `convert_climate_entity_no_hvac_modes`, `convert_climate_entity_invalid_hvac_modes`; Integration API climate entity "Features"; #11 | D-CM-1, D-CM-2 |
| The feature target_temperature follows the supported features | `src/client/entity/climate.rs:16-18`, `:93-96`, `:115-122`; the tests `convert_climate_entity_with_target_temperature_feature`, `convert_climate_entity_missing_supported_features`, `convert_climate_entity_invalid_supported_features`, `convert_climate_entity_with_target_temperature_range_feature` | D-CM-9 |
| The feature current_temperature follows the reported value | `src/client/entity/climate.rs:124-127`; `src/util/json.rs:89-91`; the tests `convert_climate_entity_with_current_temperature`, `convert_climate_entity_current_temperature_not_float`; #12 | D-CM-7 |
| The temperature range and step of Home Assistant are the options | `src/client/entity/climate.rs:129-139`, `:158-162`; `src/util/json.rs:93-98`; the tests `convert_climate_entity_with_temperature_options`, `convert_climate_entity_partial_options`, `convert_climate_entity_no_options`; Integration API climate entity "Options"; #12 | D-CM-3, D-CM-4, D-CM-5 |
| The state is the mode of the Home Assistant entity | `src/client/entity/climate.rs:34-45`; the tests `convert_climate_entity_all_states`, `climate_event_heat`, `climate_event_off`; Integration API climate entity "States" | D-CM-8, D-CM-13 |
| Temperatures are reported as Home Assistant gives them | `src/client/entity/climate.rs:47-55`; `src/util/json.rs:21-49`; the tests `climate_event_heat`, `climate_event_off`, `convert_climate_entity_with_attributes` | D-CM-1, D-CM-4, D-CM-9, D-CM-10 |
| Each state change of Home Assistant is reported with state and temperatures | `src/client/event.rs:80`, `:100-104`; `src/client/entity/climate.rs:67-82`; `src/client/model.rs:100-110` | D-CM-12 |
| The commands on and off call the services of the same meaning | `src/client/service/climate.rs:17-18`; `src/client/service/mod.rs:43-46`, `:54`, `:96-108`; the tests `turn_on`, `turn_off` | — |
| The command hvac_mode sets the mode of the Home Assistant entity | `src/client/service/climate.rs:19-32`, `:45`; the test `hvac_mode`; commit `ec7f85e` ("fix: climate cmd set_hvac_mode"); Integration API climate entity "Commands" | D-CM-2, D-CM-6 |
| A hvac_mode command without a valid mode is rejected | `src/client/service/climate.rs:21-39`; `src/client/mod.rs:919-925`; `src/server/ws/connection.rs:460-461` | — |
| The command target_temperature sets the target temperature | `src/client/service/climate.rs:47-53`; the test `set_temperature` | D-CM-4, D-CM-11 |
| A target_temperature command without a number is rejected | `src/client/service/climate.rs:48-58`; `src/client/mod.rs:919-925`; `src/server/ws/connection.rs:460-461` | — |
| Any other command is rejected | `src/client/service/climate.rs:14`; `src/client/mod.rs:905-914`; `src/server/ws/connection.rs:460-461`; #26 (the message in a log of a Remote) | D-CM-1, D-CM-9 |

## sensor-entity

Source locations of this section refer to commit `df02102`.

| Requirement | Evidence | Disposition |
|---|---|---|
| A Home Assistant sensor is offered as a sensor without features | `src/client/entity/sensor.rs:220-301` (features at `:294`); `src/client/get_states.rs:178-191`; its test `convert_sensor_entity_mappings`; `README.md` "Supported Home Assistant entities"; Integration API sensor entity ("The sensor entity has no features") | — |
| The state of a sensor is ON unless Home Assistant has no value | `src/client/event.rs:233-238`; `src/client/entity/sensor.rs:143-146`; its tests `convert_sensor_entity_unavailable_state`, `convert_sensor_entity_with_unknown_state`, `convert_sensor_entity_binary_sensor_with_invalid_state_maps_to_on_state`; v0.13.0 ("Only report the documented sensor states") | D-SE-9 |
| The value is null while Home Assistant has none | `src/client/entity/sensor.rs:123-125`; its test `sensor_value_conversion` (the cases `unavailable`, `unknown`); `README.md` "Supported Home Assistant entities"; PR 120; v0.19.0 | — |
| A sensor counts as numeric by the rules of Home Assistant | `src/client/entity/sensor.rs:17-82`, `:94-109`, `:126`; its test `numeric_sensor_follows_ha_rules`; `README.md` "Supported Home Assistant entities"; HA core `homeassistant/components/sensor/const.py` (`SensorDeviceClass`, `NON_NUMERIC_DEVICE_CLASSES`, release 2026.12.0: the same 62 classes); PR 120; v0.19.0 | D-SE-2 |
| The value of a numeric sensor is sent as a number | `src/client/entity/sensor.rs:117-135`; `src/client/entity/number.rs:285-304`; its tests `sensor_value_conversion`, `sensor_value_with_display_precision_is_numeric`; Integration API sensor entity ("Value format"); #85, PR 120; v0.19.0 | D-SE-3 |
| The value of any other sensor is sent as text | `src/client/entity/sensor.rs:126-134`; its test `sensor_value_conversion` (the cases `1.10`, `08001`, `enum`); `README.md` "Supported Home Assistant entities" | — |
| The unit is the unit of measurement of Home Assistant | `src/client/entity/sensor.rs:168-172`; its tests `convert_sensor_entity_mappings`, `sensor_event_to_entity_change_with_numeric_value` | D-SE-4 |
| Seven device classes of Home Assistant are taken over | `src/client/entity/sensor.rs:233-237`; its test `convert_sensor_entity_with_supported_device_classes` | D-SE-1, D-SE-4 |
| A point in time and a date are sent as Home Assistant gives them | `src/client/entity/sensor.rs:238-243`, `:264-276`; its test `convert_sensor_entity_with_time_device_classes`; `README.md` "Supported Home Assistant entities"; Integration API sensor entity ("Date, time and duration values"); PR 125; v0.19.1 | — |
| A time span is a duration when the Remote knows its unit | `src/client/entity/sensor.rs:84`, `:244-246`, `:305-312`; its tests `convert_sensor_entity_with_time_device_classes`, `convert_duration_sensor_with_unsupported_unit_maps_to_custom`, `convert_duration_sensor_without_display_precision`, `sensor_event_to_entity_change_with_duration_value`; PR 125; v0.19.1 | — |
| Every other sensor is a custom sensor with a label and a unit | `src/client/entity/sensor.rs:247-261`, `:314-319`; its tests `convert_sensor_entity_with_unsupported_device_class_maps_to_custom`, `convert_sensor_entity_without_device_class_maps_to_custom`; v0.18.0 and PR 100 (label and unit were not set) | D-SE-1, D-SE-5 |
| An amount of money is a custom sensor shown with two decimal places | `src/client/entity/sensor.rs:230-232`, `:88-90`, `:267`; its test `convert_monetary_sensor_maps_to_custom_with_default_decimals`; `README.md` "Supported Home Assistant entities"; v0.19.1 | — |
| The display precision of Home Assistant is the option decimals | `src/client/entity/sensor.rs:91-92`, `:264-276`; its tests `convert_sensor_entity_sets_decimals_from_display_precision`, `convert_binary_sensor_entity_ignores_display_precision`; Integration API sensor entity (option `decimals`, 0 to 6); #85, PR 120; v0.19.0 | — |
| The display precision is read again for every answer with entities | `src/client/entity_registry.rs:88-114`, `:129-164`, `:190-222`; `src/client/mod.rs:465-467`; `src/client/get_states.rs:44-57`; `src/client/get_entities.rs:43-56`; `src/client/event.rs:74`; its test `parse_entity_registry_display_from_response`; `README.md` "Supported Home Assistant entities" (Home Assistant 2023.3 or newer) | D-SE-6, D-SE-7 |
| A binary sensor has the device class binary and its Home Assistant class as unit | `src/client/entity/sensor.rs:126`, `:155-166`, `:234`, `:268-270`; its tests `convert_binary_sensor_entity`, `convert_sensor_entity_binary_sensor_with_invalid_state_maps_to_on_state`, `convert_binary_sensor_entity_ignores_display_precision`; Integration API sensor entity ("Binary Device Class"); #13, PR 74; v0.13.0 | D-SE-9 |
| A text value is translated as Home Assistant shows it | `src/client/translations.rs:51-74`, `:89-106`, `:140-166`; `src/client/entity_registry.rs:144-158`, `:210-221`; `src/client/get_states.rs:180-188`; `src/client/event.rs:75-82`; its tests `translate_uses_ha_lookup_order`, `apply_replaces_text_value`, `parse_sensor_state_translations_from_response`; PR 126; v0.19.1 | D-SE-5, D-SE-7 |
| Numbers, dates and binary sensors are not translated | `src/client/translations.rs:20-21`, `:95-102`; its test `apply_replaces_text_value` | — |
| The translations are in the language of the Remote | `src/controller/mod.rs:158-170`; `src/controller/handler/r2_connection.rs:30`; `src/controller/handler/r2_event.rs:32-33`; `src/controller/handler/r2_response.rs:40-58`; `src/controller/handler/ha_connection.rs:146-150`; `src/client/mod.rs:104-105`, `:195`; `src/client/translations.rs:168-183`; `README.md` "Supported Home Assistant entities" | D-SE-8, D-SE-10 |
| The language code of the Remote is turned into a Home Assistant language | `src/client/translations.rs:110-134`; its test `ha_language_from_remote_language_code` | — |
| A changed language is used for the values that follow | `src/client/translations.rs:187-205`; `src/client/entity_registry.rs:88-101`; `README.md` "Supported Home Assistant entities" | D-SE-6 |
| Without translations the values are sent as Home Assistant gives them | `src/client/entity_registry.rs:126-142`, `:166-187`; `src/client/translations.rs:95-100`; its test `apply_without_translations_keeps_value`; `README.md` "Supported Home Assistant entities" (Home Assistant 2023.3 or newer) | — |
| A change of a sensor is reported with its state, value and unit | `src/client/event.rs:73-84`; `src/client/entity/sensor.rs:193-209`; its tests `sensor_event_to_entity_change_with_numeric_value`, `sensor_event_to_entity_change_with_duration_value` | D-SE-7, D-SE-11 |
| A command to a sensor is rejected | `src/client/service/mod.rs:75-77`; `src/server/ws/connection.rs:461`; Integration API sensor entity ("The sensor entity doesn't support any commands") | — |

## number-entity

Source locations of this section refer to commit `df02102`.

| Requirement | Evidence | Disposition |
|---|---|---|
| A number, an input number and a counter are offered as a number with the feature value | `src/client/entity/number.rs:343-407` (the feature at `:400`; the conversion never fails); `src/client/get_states.rs:202-207`; its test `convert_number_entity_with_float_state`; `README.md` "Supported Home Assistant entities" and "Number entity mapping"; v0.19.0 and PR 119; #128; Integration API number entity (the feature `value`) | D-NU-10 |
| The state of a number is ON, UNAVAILABLE or UNKNOWN | `src/client/entity/number.rs:195-205`; its test `parse_number_state`; `README.md` "Number entity mapping"; Integration API number entity (States) | — |
| The value of a number is the state of Home Assistant | `src/client/entity/number.rs:198-199`, `:287-291`, `:294-304`, `:306-315`; its tests `parse_number_state`, `round_to_significant_digits`, `number_json_value`, `convert_number_entity_with_too_small_step_is_limited`, `convert_unavailable_number_entity_without_unit`; `README.md` "Number entity mapping" | D-NU-8 |
| The value range of a number and an input number comes from min, max and step | `src/client/entity/number.rs:56-82`, `:360-373`; its tests `convert_input_number_with_half_steps`, `convert_number_entity_without_range_attributes_uses_ha_defaults`; Integration API number entity (the defaults of `min`, `max` and `step`) | D-NU-9 |
| The value range of a counter comes from minimum, maximum and step | `src/client/entity/number.rs:64-72`, `:361-369`; its tests `convert_bounded_counter`, `convert_unbounded_counter_sets_null_limit`, `counter_ignores_min_max_attributes_of_number_entities`; `README.md` "Number entity mapping" | — |
| A step below 0.000001 is offered as 0.000001 | `src/client/entity/number.rs:23-24`, `:72-73`, `:353-358`; its test `convert_number_entity_with_too_small_step_is_limited`; Integration API number entity (the option `step`) | — |
| The option decimals follows the step and the limits | `src/client/entity/number.rs:25-26`, `:80`, `:263-277`, `:374-377`; its tests `decimals`, `convert_number_entity_with_fine_step`, `convert_input_number_with_half_steps` | — |
| Unit and display mode are taken from Home Assistant | `src/client/entity/number.rs:207-213`, `:221`, `:253-260`, `:378-386`; its tests `convert_number_display_mode`, `convert_unavailable_number_entity_without_unit` | D-NU-5 |
| The device class is taken over where the Remote has the same one | `src/client/entity/number.rs:220`, `:234-250`, `:396`; its test `convert_number_device_class`; `README.md` "Number entity mapping"; Integration API number entity (Device Classes); HA core `homeassistant/components/input_number/__init__.py` (a device class since 2026.11.0) | D-NU-5, D-NU-6 |
| A change of a number is reported with its state and value | `src/client/event.rs:67-72`; `src/client/entity/number.rs:306-338`; its tests `number_event_to_entity_change_with_value`, `number_event_to_entity_change_from_ha_event`, `number_event_to_entity_change_unavailable` | D-NU-4 |
| A changed value range reaches a Remote with the next reading of the entities | `src/client/event.rs:133-152`; `README.md` "Number entity mapping", Limitations; Integration API number entity (the options are static) | D-NU-2 |
| The commands use the range and the value Home Assistant last gave | `src/client/mod.rs:95`, `:191`; `src/client/event.rs:67-72`, `:138-152`; `src/client/get_states.rs:202-207`; `src/client/service/mod.rs:65-70`; `src/client/ws_handler.rs:156-182` (not cleared at a reconnection); `src/controller/handler/ha_connection.rs:123-167` (a new client for a started connection) | D-NU-1, D-NU-3 |
| The command set_value sends the value rounded to the step and within the range | `src/client/service/number.rs:49-71`, `:131-144`; `src/client/entity/number.rs:90-94`, `:113-116`; `src/client/service/mod.rs:43-46`, `:101-113`; its tests `set_value_is_rounded_and_clamped`, `set_value_with_fractional_step`, `normalize_number_value`; `README.md` "Number entity mapping"; HA core `homeassistant/components/number/services.yaml`, `input_number/services.yaml` (`set_value`) | D-NU-7 |
| The command set_value of a counter sends a whole multiple of the step | `src/client/service/number.rs:65-70`, `:132-137`; `src/client/entity/number.rs:104-111`; its tests `counter_set_value_uses_multiple_of_step`, `set_value_without_limits`, `normalize_counter_value`; HA core `homeassistant/components/counter/entity.py` (`async_set_value`: a whole number within the limits that is a multiple of the step) | — |
| The command set_value passes the value on while the range is not known | `src/client/service/number.rs:65-69`; its test `set_value_without_cached_state_passes_value` | D-NU-3 |
| The command set_value needs a numeric value | `src/client/service/number.rs:50-63`; `src/client/mod.rs:923-929`; `src/server/ws/connection.rs:461`; its tests `set_value_with_invalid_value_returns_bad_request`, `set_value_with_duration_ignores_duration`; Integration API number entity (the feature `transition`) | D-NU-10 |
| Increment and decrement of an input number and a counter use their own services | `src/client/service/number.rs:91-111`; its tests `native_increment_decrement_without_step`, `native_increment_decrement_without_cached_state`, `native_increment_with_entity_step_parameter`, `native_counter_increment_decrement_without_limits`; HA core `homeassistant/components/input_number/services.yaml`, `counter/services.yaml` (`increment`, `decrement`) | D-NU-11 |
| Increment and decrement with another step, and of a number, set a calculated value | `src/client/service/number.rs:92-98`, `:113-127`; its tests `number_increment_decrement_uses_set_value`, `number_increment_with_fractional_step`, `increment_decrement_with_custom_step_uses_set_value`, `counter_increment_decrement_with_custom_step_and_one_limit`, `input_number_with_limited_step_uses_set_value`; HA core `homeassistant/components/number/services.yaml` (only `set_value`) | D-NU-7 |
| A calculated increment or decrement needs a known value | `src/client/service/number.rs:113-120`; `src/server/ws/connection.rs:470-472`; its tests `number_increment_decrement_with_unknown_value_is_unavailable`, `increment_with_custom_step_without_cached_state_is_unavailable` | D-NU-3 |
| A step that is not a positive number is rejected | `src/client/service/number.rs:73-84`; its test `increment_decrement_with_invalid_step_returns_bad_request` | — |
| Commands in quick succession build on the value the driver expects | `src/client/entity/number.rs:31-33`, `:136-145`, `:153-158`; `src/client/service/number.rs:101-105`, `:139-143`; `src/client/service/mod.rs:115-119`; `src/client/event.rs:148`; its tests `repeated_increments_use_optimistic_value`, `increment_after_optimistic_value_timeout_uses_ha_value`, `native_increment_expected_value_uses_optimistic_value`, `current_value_uses_recent_optimistic_value`, `keep_optimistic_value_of_previous_state`; `README.md` "Number entity mapping" | D-NU-1 |
| Other commands of a number are rejected | `src/client/service/number.rs:45`; `src/client/mod.rs:909-918`; its test `invalid_command_returns_bad_request`; Integration API number entity (Commands) | D-NU-12 |

## select-entity

Source locations of this section refer to commit `df02102`.

| Requirement | Evidence | Disposition |
|---|---|---|
| A select is offered without features and with a list icon | `src/client/entity/select.rs:73-96` (the icon at `:89`); `src/client/get_states.rs:122`, `:201`; its test `test_convert_select_entity`; `README.md` "Supported Home Assistant entities"; Integration API select entity ("The select entity has no features"); v0.15.0 and PR 83 | D-SL-6 |
| The list of options is that of Home Assistant | `src/client/entity/select.rs:47-51`; its tests `test_convert_select_entity`, `test_select_event_to_entity_change` | D-SL-4 |
| The current option is the state of Home Assistant | `src/client/entity/select.rs:42-45`; its tests `test_convert_select_entity`, `test_input_select_event_to_entity_change` | — |
| The state tells whether the current option is one of the options | `src/client/entity/select.rs:21-40`; its test `test_select_state_mapping`; Integration API select entity (states) | D-SL-3 |
| A changed option and a changed list are reported | `src/client/event.rs:66`; `src/client/entity/select.rs:56-71`; its tests `test_select_event_to_entity_change`, `test_input_select_event_to_entity_change`; Integration API select entity (events: `state`, `current_option`, `options`) | D-SL-7 |
| A select command calls the service of the same name | `src/client/service/select.rs:12-30`; `src/client/service/mod.rs:43-46`, `:64`, `:100-110`; HA core `homeassistant/components/select/services.py` and `homeassistant/components/input_select/services.py` at 2026.12.0 (the five services of both domains) | — |
| The option and the cycle parameter are sent as service data | `src/client/service/select.rs:16-26`; Integration API select entity (commands: `option`, `cycle`); HA core `homeassistant/components/select/services.py` (`SelectServiceArgument.OPTION`, `SelectServiceArgument.CYCLE`) | D-SL-1, D-SL-2 |
| The command select_option needs an option | In the commit of PR 165: `src/client/service/select.rs` (`SelectCommand::SelectOption`), its test `select_option_without_an_option_returns_bad_request`; a Home Assistant 2026.12.2 server on 2026-12-23 | D-SL-1 |
| An unknown select command is rejected | `src/client/service/select.rs:13`; `src/client/mod.rs:909-918` | — |

## remote-entity

Source locations of this section refer to commit `df02102`.

| Requirement | Evidence | Disposition |
|---|---|---|
| A remote is offered with the features send_cmd, on_off and toggle | `src/client/entity/remote.rs:31-60` (the features at `:49-53`); `src/client/get_states.rs:177`; its tests `convert_ha_entity`, `convert_ha_entity_off_state`; `README.md` "Supported Home Assistant entities"; Integration API remote entity (features); v0.9.0, #23 and PR 55 | D-RM-2, D-RM-5 |
| A remote has no options | `src/client/entity/remote.rs:55-57`; Integration API remote entity (options) | D-RM-4 |
| The state is the only attribute of a remote | `src/client/entity/remote.rs:62-73`; `src/client/event.rs:240-250`; its tests `convert_ha_entity`, `convert_ha_entity_off_state`, `convert_ha_entity_unknown_state`, `convert_ha_entity_invalid_state_error` | D-RM-3 |
| A changed state of a remote is reported | `src/client/event.rs:98`; `src/client/entity/remote.rs:14-29`; its test `remote_event_on` | D-RM-12 |
| The commands on, off and toggle call the power services | `src/client/service/remote.rs:14-17`; its test `basic_commands_return_correct_ha_service` | — |
| The command send_cmd calls send_command with one command | `src/client/service/remote.rs:18`, `:30-48`, `:72`; its test `send_cmd_with_valid_command_returns_send_command`; HA core `homeassistant/components/remote/services.py` at 2026.12.0 (`RemoteService.SEND_COMMAND`) | D-RM-1, D-RM-11 |
| The command send_cmd_sequence calls send_command once with the list | `src/client/service/remote.rs:19`, `:36-48`, `:72`; its tests `send_cmd_sequence_with_valid_array_returns_send_command`, `send_cmd_sequence_with_empty_array_returns_ok` | D-RM-7, D-RM-8 |
| Repeat, delay and hold are sent in the units of Home Assistant | `src/client/service/remote.rs:55-71`; its tests `send_cmd_with_repeat_parameter_adds_num_repeats`, `send_cmd_with_delay_parameter_converts_to_seconds`, `send_cmd_with_hold_parameter_converts_to_seconds`, `send_cmd_with_all_parameters`, `send_cmd_sequence_with_all_parameters`, `send_cmd_with_zero_delay_converts_correctly`, `send_cmd_with_zero_hold_converts_correctly`; Integration API remote entity (commands: `repeat`, `delay`, `hold`); HA core `homeassistant/components/remote/const.py` (`ATTR_NUM_REPEATS`, `ATTR_DELAY_SECS`, `ATTR_HOLD_SECS` and their defaults) | D-RM-6, D-RM-9, D-RM-10 |
| A send command without a usable command is rejected | `src/client/service/remote.rs:30-54`; `src/client/mod.rs:923-929`; its tests `send_cmd_without_params_returns_bad_request`, `send_cmd_without_command_parameter_returns_bad_request`, `send_cmd_sequence_without_sequence_parameter_returns_bad_request`, `send_cmd_with_invalid_command_type_returns_bad_request`, `send_cmd_sequence_with_invalid_sequence_type_returns_bad_request`, `send_cmd_with_empty_string_command_returns_bad_request` | — |
| The command stop_send and unknown commands are rejected | `src/client/service/remote.rs:12`, `:20-24`; `src/client/mod.rs:909-918`; its tests `stop_send_command_is_not_supported_and_returns_bad_request`, `invalid_command_ids_return_bad_request` | D-RM-5 |

## media-player-entity

Source locations of this section refer to commit `18b9b70`. "HA core" is the source of Home
Assistant (`home-assistant/core`, tag `2026.12.0`), read on 2026-12-23.

| Requirement | Evidence | Disposition |
|---|---|---|
| A Home Assistant media player is offered as a media player without options | `src/client/get_states.rs:163-176`; `src/client/entity/media_player.rs:118-125`, `:260-272`; its tests `convert_media_player_basic`, `convert_media_player_entity_structure`; `README.md` "Supported Home Assistant entities"; #14 (volume steps cannot be read) | D-MP-10 |
| The device class of a media player is taken over for five classes | `src/client/entity/media_player.rs:126-130`; its tests `convert_media_player_with_device_class`, `convert_media_player_invalid_device_class`; Integration API media player entity ("Device Classes"); HA core `components/media_player/const.py` (`MediaPlayerDeviceClass`) | D-MP-11 |
| Seven media features are always listed | `src/client/entity/media_player.rs:196-202`; its tests `convert_media_player_no_features`, `convert_media_player_missing_supported_features`, `convert_media_player_progress_without_seek`, `idle_player_can_report_progress_on_later_playback`; v0.18.0 and PR 105 | — |
| Power and volume features follow what the player supports | `src/client/entity/media_player.rs:22-43`, `:133-155`; its tests `convert_media_player_turn_on_only`, `convert_media_player_turn_on_off_combined`, `convert_media_player_mute_feature`, `convert_media_player_invalid_supported_features`; HA core `components/media_player/const.py` (`MediaPlayerEntityFeature`); #33 | D-MP-2, D-MP-6 |
| Playback features follow what the player supports | `src/client/entity/media_player.rs:156-173`, `:193-195`; its tests `convert_media_player_partial_features`, `convert_media_player_seek_feature`, `convert_media_player_all_features` | — |
| Source, sound mode and media features follow what the player supports | `src/client/entity/media_player.rs:148-150`, `:174-192`; its test `convert_media_player_all_features`; v0.3.0 (source and sound mode); v0.16.0 and PR 88, v0.16.1 and PR 89 | — |
| No other feature is listed | `src/client/entity/media_player.rs:41`, `:137-202`; `src/client/service/media_player.rs:185-190`; `README.md` "Supported Home Assistant entities" ("Group members are not supported"); PR 142; `src/client/media_player_queue.rs:11-21` | D-MP-1, D-MP-2, D-MP-7, D-MP-9, D-MP-19, D-MP-20 |
| The play actions are listed with the entity | `src/client/entity/media_player.rs:245-258`; `src/controller/handler/ha_event.rs:187-196`; v0.16.3 and PR 92; Integration API media player entity ("Media Play Action") | — |
| The media classes for a search are listed with the entity | `src/client/entity/media_player.rs:214-243`; `src/controller/handler/ha_event.rs:187-196`; v0.16.0 and PR 88; Integration API media player entity ("Media Classes") | D-MP-18 |
| The state of a media player follows its state in Home Assistant | `src/client/entity/media_player.rs:53-58`; `src/client/event.rs:240-250`; its test `convert_media_player_all_states`; v0.3.0 (`standby`, `buffering`); HA core `components/media_player/const.py` (`MediaPlayerState`) | D-MP-12 |
| A media player with another state is not offered and not reported | `src/client/entity/media_player.rs:56`; `src/client/event.rs:240-250`; `src/client/get_states.rs:223-229`; `src/client/mod.rs:491-497` | — |
| Volume and mute are taken from Home Assistant | `src/client/entity/media_player.rs:61-64`; its test `convert_media_player_with_attributes` | D-MP-5 |
| Media information is passed on, and cleared when Home Assistant gives none | `src/client/entity/media_player.rs:65-77`; `src/util/json.rs:51-70`; its tests `convert_media_player_with_attributes`, `convert_media_player_idle_nullifies_media_attributes`, `idle_player_can_report_progress_on_later_playback`; #103, PR 106, v0.19.0; v0.12.2 and PR 68 (media type, changed again by PR 88); HA core `components/media_player/entity.py` (`PROP_TO_ATTR`, `state_attributes`) | D-MP-3, D-MP-17, D-MP-19 |
| Repeat, shuffle, source and sound mode are taken from Home Assistant | `src/client/entity/media_player.rs:78-85`; v0.3.0; HA core `components/media_player/const.py` (`RepeatMode`) | — |
| The image of the media is an address a Remote can load | `src/client/entity/media_player.rs:87-93`; `src/client/mod.rs:176-183`, `:931-954`; HA core `components/media_player/entity.py` (`entity_picture`, `media_image_local`) | D-MP-16 |
| The time of the media position is given on the clock of the driver's host | `src/client/clock.rs:62-96`; `src/client/event.rs:86-97`; `src/client/get_states.rs:169-175`; its tests `server_clock_behind_is_converted`, `server_clock_ahead_is_converted`, `converted_timestamp_is_not_in_the_future`; PR 141; v0.12.2 and PR 68 (the attribute is passed on); Integration API media player entity ("Media position") | D-MP-14 |
| The clock difference is learned from the events of Home Assistant | `src/client/clock.rs:20-22`, `:41-60`; `src/client/event.rs:45-51`; `src/client/model.rs:95-96`; its tests `smallest_difference_of_the_events_is_used`, `old_events_are_forgotten`; PR 141 | D-MP-14 |
| Without a known clock difference the time is passed on unchanged | `src/client/clock.rs:74-87`; `src/client/entity/media_player.rs:66`; its tests `timestamp_is_kept_while_the_clock_difference_is_unknown`, `other_values_are_kept`; PR 141 | D-MP-15, D-HA-5 |
| A converted time is repeated unchanged | `src/client/clock.rs:34-38`, `:77-82`, `:91-94`; its test `repeated_timestamp_keeps_its_converted_value`; PR 141; Integration API media player entity ("Media position": the timestamp changes only when the position was read again) | D-MP-14 |
| A change of a media player is reported with its state and attributes | `src/client/event.rs:86-109`; `src/client/entity/media_player.rs:99-116`; `src/client/get_states.rs:163-176`; `src/controller/handler/ha_event.rs:187-196`; its test `idle_player_can_report_progress_on_later_playback` | D-MP-13 |
| The power commands call turn_on, turn_off and toggle | `src/client/service/media_player.rs:16-18`; `src/client/service/mod.rs:62`; HA core `components/media_player/services.py` (`TURN_ON`, `TURN_OFF`, `TOGGLE`) | D-MP-7, D-MP-8 |
| The playback commands call the media services | `src/client/service/media_player.rs:19-22`, `:184` | D-MP-8 |
| The command seek sends the position in seconds | `src/client/service/media_player.rs:23-35`; `src/client/mod.rs:920-929`; `src/server/ws/connection.rs:460-461`; HA core `components/media_player/services.py` (`MEDIA_SEEK`, `seek_position`) | D-MP-5 |
| The volume commands call the volume services | `src/client/service/media_player.rs:36-49`; its tests `volume_cmd_returns_proper_request`, `volume_cmd_with_invalid_volume_param_returns_bad_request`, `volume_cmd_with_invalid_param_object_returns_bad_request` | D-MP-5, D-MP-6 |
| The commands mute and unmute call volume_mute | `src/client/service/media_player.rs:55-62`; HA core `components/media_player/services.py` (`VOLUME_MUTE`, `is_volume_muted`); #33 | D-MP-2 |
| The commands repeat and shuffle call repeat_set and shuffle_set | `src/client/service/media_player.rs:63-86`; HA core `components/media_player/services.py` (`REPEAT_SET`, `SHUFFLE_SET`) | — |
| The commands for source and sound mode call the select services | `src/client/service/media_player.rs:126-151`; v0.3.0; v0.5.0 and PR 30 (the parameter `mode`) | — |
| The command play_media calls play_media with the media identifier and type | `src/client/service/media_player.rs:152-165`, `:182`; its tests `play_media_cmd_maps_action_to_enqueue`, `play_media_cmd_without_action_omits_enqueue`; v0.16.0 and PR 88; HA core `components/media_player/const.py` (`MEDIA_PLAYER_PLAY_MEDIA_SCHEMA`) | D-MP-4 |
| A play_media command without a media type is sent with an empty type | In the commit of PR 165: `src/client/service/media_player.rs` (`MediaPlayerCommand::PlayMedia`), its test `play_media_cmd_without_media_type_sends_an_empty_content_type`; a Home Assistant 2026.12.2 server on 2026-12-23 | D-MP-4 |
| The action of play_media is sent as enqueue | `src/client/service/media_player.rs:166-181`; its tests `play_media_cmd_maps_action_to_enqueue`, `play_media_cmd_without_action_omits_enqueue`; PR 89, PR 148; HA core `components/media_player/const.py` (`MediaPlayerEnqueue`) | D-MP-5 |
| Commands without a Home Assistant service are rejected | `src/client/service/media_player.rs:13`, `:50-54`, `:87-125`, `:185-190`; `src/client/mod.rs:909-918`; `src/server/ws/connection.rs:460-461`; #33 | D-MP-2, D-MP-9 |

## media-browsing

Source locations of this section refer to commit `18b9b70`. "Integration API" is the media player
entity document of `unfoldedcircle/core-api` (`doc/entities/entity_media_player.md`, "Media
Browsing", "Media Search", "Media Playback"); "HA core" is the source of Home Assistant
(`home-assistant/core`) at the tag `2026.12.0`.

| Requirement | Evidence | Disposition |
|---|---|---|
| Media is browsed through the media player of Home Assistant | `src/client/media_player_browsing.rs:42-66`, `:94-112`; its test `browse_global_media_source_uses_media_player`; `src/controller/handler/r2_request.rs:239-245`, `:363-381`; PR 148; PR 147 | D-MB-1 |
| The top level is browsed without a media id and type, an item with both | `src/client/media_player_browsing.rs:144-160`; `src/client/model.rs:373-382`; its tests `browse_root_omits_media_scope`, `browse_item_always_sends_both_media_fields`; #138; v0.20.0 and PR 139; HA core `homeassistant/components/media_player/__init__.py` (`websocket_browse_media`: "media_content_type and media_content_id must be provided together"); Integration API ("an empty string … does not mean no value") | — |
| An item of Home Assistant becomes a media item | `src/client/model.rs:430-473`; Integration API (`BrowseMediaItem`) | D-MB-10, D-MB-11 |
| Media class and type are taken over as Home Assistant names them | `src/client/model.rs:475-529` (the note at `:504`) | — |
| Flags of an item are read leniently | `src/client/model.rs:438-444`, `:556-574`; its tests `test_best_effort_bool_*` and `deserialize_ha_browse_media_result_with_invalid_bools_uses_default`; v0.16.2 and PR 91 | — |
| The thumbnail of an item is an address a Remote can load | `src/client/media_player_browsing.rs:228-244`, `:301-308`; `src/client/mod.rs:176-183`, `:931-954`; `src/client/model.rs:462-468`; v0.20.0 and PR 139 ("Filter empty media thumbnail URLs") | D-MB-8 |
| The answer holds the browsed item with one level of children | `src/client/media_player_browsing.rs:194-253`; `src/client/model.rs:449-473` (`items` of a converted item); Integration API ("only one level of nesting") | D-MB-10 |
| Sources that hold no music are left out | `src/client/media_player_browsing.rs:31-40`, `:208`, `:283`; v0.16.4 and PR 94; v0.20.0 and PR 139 | D-MB-12 |
| Items without a title are left out | `src/client/media_player_browsing.rs:210-220`, `:285-294`; `src/client/model.rs:432-433`; v0.16.4 and PR 93 | D-MB-10 |
| The driver makes the pages of an answer | `src/client/media_player_browsing.rs:50`, `:199-227`, `:249-252`; Integration API (`paging`, `pagination`) | D-MB-2, D-MB-3, D-MB-4, D-MB-5 |
| A search is sent to the media player of Home Assistant | `src/client/media_player_browsing.rs:68-92`, `:114-142`; `src/client/model.rs:394-407`; its tests `search_root_omits_media_scope`, `search_player_library_always_sends_both_media_fields`; `src/controller/handler/r2_request.rs:246-251`, `:383-401`; HA core `homeassistant/components/media_player/__init__.py` (`websocket_search_media`) | D-MB-6 |
| A media source of Home Assistant is searched with its own request | `src/client/media_player_browsing.rs:121-131`; its test `search_global_media_source_uses_media_source`; v0.20.0 and PR 139; HA core `homeassistant/components/media_source/http.py` (`websocket_search_media`) | D-MB-9 |
| The answer to a search is a list of media items | `src/client/media_player_browsing.rs:255-315`; `src/client/model.rs:409-422`; Integration API (`SearchMediaItem`) | D-MB-3 |
| An error of Home Assistant is answered with a matching result code | `src/client/model.rs:531-554`; `src/client/media_player_browsing.rs:184-191`, `:268-275`; `src/server/ws/connection.rs:453-476` | D-MB-7 |
| Two errors are told by their message | `src/client/model.rs:536-551` | — |
| A request that gets no answer is answered with an error | `src/client/media_player_browsing.rs:25-26`, `:162-173`; `src/client/mod.rs:407-416`; `src/client/ws_handler.rs:172-180`; `src/server/ws/connection.rs:457-459`, `:470-472`; v0.18.0 and PR 100 | D-MB-13 |
| Without a connection to Home Assistant nothing is browsed or searched | `src/controller/handler/r2_request.rs:128-134`, `:239-251`, `:372`, `:392`; `src/server/ws/connection.rs:460-465`; `src/util/from_msg_data.rs:10-15`; v0.18.0 and PR 100 | D-MB-4 |
| An item is played and browsed further with the id and type it was given | `src/client/model.rs:452`, `:458`; `src/client/service/media_player.rs:153-165`; Integration API ("Media Playback": the exact same values as returned) | D-MB-6, D-MB-11 |

## voice-assist

Source locations of this section refer to commit `18b9b70`. No unit test covers voice; the tool
`voice-command` (`src/bin/voice_command.rs`) runs a session against a Home Assistant server by
hand. "HA core" is the source of Home Assistant (`home-assistant/core`) at the tag `2026.12.0`,
"Integration API voice assistant entity" the document `doc/entities/entity_voice_assistant.md`
and "voice protobuf" the file `integration-api/ucr_integration_voice.proto` of
`unfoldedcircle/core-api`.

| Requirement | Evidence | Disposition |
|---|---|---|
| Only pipelines with speech-to-text are used | `src/client/messages.rs:83-95`; `src/client/assist/call_pipeline.rs:137-154`; `src/client/get_entities.rs:101-104`, `:117-118`; #79 (a pipeline without a speech-to-text engine); v0.14.0 and PR 78 | D-VA-2 |
| The entity has a name, an icon and the state ON | `src/client/get_entities.rs:105-115`, `:159-174`; `src/client/mod.rs:391`; Integration API voice assistant entity (the state `ON`); v0.14.1 ("Voice assistant entity state updates") | D-VA-3, D-VA-5 |
| Each pipeline is a profile of the entity | `src/client/get_entities.rs:131-151`; `src/client/model.rs:318-331`; Integration API voice assistant entity ("Profiles") | — |
| The preferred pipeline gives the preferred profile and the features of the entity | `src/client/get_entities.rs:117-129`, `:153-157`; `src/client/assist/call_pipeline.rs:145-153`; HA core `homeassistant/components/assist_pipeline/pipeline.py` (`preferred_pipeline` of the list); v0.14.1 ("the correct response_speech attribute") | D-VA-4 |
| The entity asks for mono audio of 16 kHz in 16 bit | `src/client/get_entities.rs:153-155`; `uc_api` 0.27.1 `AudioConfiguration::default`; Integration API voice assistant entity ("Audio Configuration") | D-VA-9 |
| Pipelines that cannot be read leave the entity as it was | `src/client/get_entities.rs:30-42`, `:50-53`; `src/client/get_states.rs:31-43`, `:51-54`; `src/client/assist/call_pipeline.rs:117-126`, `:163-164`; `src/client/mod.rs:92`, `:217`; `src/client/ws_handler.rs:156-182` (the pipelines are not reset with a connection) | D-VA-1 |
| The command voice_start starts a pipeline run | `src/controller/handler/r2_request.rs:271-275`, `:321-324`, `:328-331`, `:337-346`; `src/client/assist/call_pipeline.rs:38-48`; `src/client/model.rs:280-299`, `:334-362`; HA core `homeassistant/components/assist_pipeline/websocket_api.py` (`websocket_run`: `start_stage`, `end_stage`, `input.sample_rate`); Integration API voice assistant entity (`voice_start`) | D-VA-9, D-VA-18 |
| The profile and the timeout of voice_start are passed on | `src/controller/handler/r2_request.rs:325-327`, `:332-335`; `src/client/assist/call_pipeline.rs:41`, `:47`; `src/client/model.rs:346-349`, `:358-361`; HA core `websocket_api.py` (`websocket_run`: `timeout`, by default 300 seconds) | D-VA-7 |
| voice_start needs a session identifier | `src/controller/handler/r2_request.rs:308-320`; `src/client/mod.rs:923-929`; `src/client/model.rs:43-70`; `src/server/ws/connection.rs:460-461` | D-VA-16, D-VA-19 |
| voice_start is answered when Home Assistant has accepted the run | `src/controller/handler/r2_request.rs:337-360`; `src/client/assist/call_pipeline.rs:58-93`, `:171-195`; `src/client/mod.rs:544-553`; `src/server/ws/connection.rs:453-477`; HA core `websocket_api.py` (`websocket_run`: `send_error` with the code of the pipeline error, `send_result` before the run) | D-VA-6 |
| voice_start is the only command | `src/controller/handler/r2_request.rs:300-306`; `src/client/mod.rs:909-918`; `uc_api` 0.27.1 `IntgVoiceAssistantCommand` | — |
| The start of a run makes the session ready | `src/client/event.rs:175-178`, `:214-218`; `src/controller/handler/ha_event.rs:47-50`, `:146-156`; `src/client/model.rs:164-173`, `:192-199`; HA core `websocket_api.py` (`websocket_run`: `runner_data.stt_binary_handler_id`) | D-VA-6, D-VA-12 |
| The audio of the Remote is passed on unchanged | `src/server/ws/connection.rs:318-332`, `:369-386`; `src/controller/handler/r2_request.rs:425-440`; `src/client/assist/mod.rs:14-41`; `src/client/mod.rs:595-607`; voice protobuf (`RemoteVoiceBegin`, `RemoteVoiceData`, `RemoteVoiceEnd`) | D-VA-8, D-VA-9 |
| The end of the audio is a message without samples | `src/server/ws/connection.rs:387-393`; `src/client/assist/mod.rs:33-37`; HA core `websocket_api.py` (`websocket_run`: the audio ends with an empty chunk) | D-VA-14 |
| Audio without a ready session is dropped | `src/client/assist/mod.rs:18-31`; `src/server/ws/connection.rs:371-376` | D-VA-10 |
| The recognised text is reported | `src/controller/handler/ha_event.rs:63-73`; `src/client/model.rs:211-220` | — |
| The answer of the assistant is reported as a text | `src/controller/handler/ha_event.rs:76-108`; `src/client/model.rs:232-263` | D-VA-17 |
| The spoken answer is reported with an address the Remote can fetch | `src/client/event.rs:199-211`; `src/client/mod.rs:176-181`; `src/controller/handler/ha_event.rs:110-120`; `src/client/model.rs:186-209` | D-VA-15 |
| The end of a run finishes the session | `src/controller/handler/ha_event.rs:51-54`; `src/client/event.rs:181-185` | D-VA-13 |
| An error of the pipeline is reported with a code of the Integration API | `src/controller/handler/ha_event.rs:121-143`; `src/client/event.rs:186-189`; `uc_api` 0.27.1 `AssistantErrorCode`; HA core `websocket_api.py` (`websocket_run`: the event `error` with the code `timeout`) and `default_pipeline.py` (the other codes) | D-VA-11 |
| The other events of a pipeline are not reported | `src/controller/handler/ha_event.rs:55-62`, `:70-72`, `:74-75`, `:109`, `:117-119`; `src/client/mod.rs:544-553`; `src/client/model.rs:115-161` | — |
| The events of a run are reported for a limited time | `src/client/mod.rs:832-843`; `src/client/event.rs:159-170`, `:181-189`; `src/client/assist/call_pipeline.rs:24` | D-VA-13, D-VA-14 |

## driver-runtime

Source locations of this section refer to commit `b86bce6`. "SDK" is integration-rust-sdk at its
commit `672ca83` (its living specs in `openspec/specs/` and its book in `docs/book/`); the
"configuration library" is the crate `config` 0.15.27.

| Requirement | Evidence | Disposition |
|---|---|---|
| The command line shows the help and the version | `src/main.rs:38-43` | D-DR-1 |
| The driver gives one version everywhere | `build.rs:29-63`; `src/startup.rs:12-23`; `src/main.rs:40`, `:180`; `src/configuration.rs:450`; `src/controller/handler/r2_request.rs:74`; v0.14.0 ("Remove the 'v'-prefix from the version information") | D-DR-2 |
| The version answer names the driver, its version and the API model | `src/controller/handler/r2_request.rs:33-40`, `:61-77`; `resources/driver.json:11-13` | D-DR-3 |
| The metadata answer holds the driver metadata with the version of the driver | `src/controller/handler/r2_request.rs:78-80`; `src/configuration.rs:429-453`; `resources/driver.json`; `resources/README.md`; v0.2.0 | D-DR-4 |
| Remotes connect to the path /ws on port 8000 | `src/server/ws/mod.rs:59-65`; `src/configuration.rs:100-114`; `src/main.rs:73-96`, `:113-121`; `docker/Dockerfile:3`; `docker/README.md` "Run" | D-DR-5, D-DR-6 |
| Address and ports follow the environment | `src/configuration.rs:91-122`, `:382`; `src/main.rs:113-151`; `README.md` "Configuration" (the example `UC_INTEGRATION_INTERFACE`) and "Environment Variables" (the last paragraph); the configuration library, `src/env.rs` (`collect`) | D-DR-7, D-DR-8 |
| The secure listener serves the same endpoint with a certificate from two files | `src/main.rs:88-92`, `:123-137`; `src/util/certificates.rs:19-47`; `src/configuration.rs:124-128`; v0.2.0 ("initial TLS WebSocket client and server support") | D-DR-8 |
| A setting of a path without an underscore follows the environment | `src/configuration.rs:379-384`; the configuration library, `src/env.rs` (`collect`: prefix, lower case, separator replaced by a dot) and `src/value.rs` (`into_bool`); `README.md` "Configuration"; `docker/README.md` "Run" | D-DR-7 |
| The driver takes its other environment variables as their capabilities define | `src/configuration.rs:29-73`; `README.md` "Environment Variables" | D-DR-9 |
| The driver does not start with settings it cannot use | `src/main.rs:64`, `:88-96`, `:113-151`; `src/util/certificates.rs:26-44` and its test `load_ssl_with_invalid_cert_paths_returns_error`; `src/configuration.rs:346-360` | D-DR-10 |
| Without a token every Remote is accepted and told so first | `src/server/ws/mod.rs:71-86`; `src/server/ws/connection.rs:94-102`; `src/configuration.rs:130-134`; `src/main.rs:68` | D-DR-11 |
| A silent Remote is disconnected | `src/server/ws/connection.rs:134-148`, `:201-218`; `src/configuration.rs:317-325`; `src/main.rs:68` | D-DR-12 |
| A frame of a Remote is limited to 128 KiB | `src/server/ws/mod.rs:97-102`; `src/server/ws/connection.rs:160-164` | D-DR-13 |
| The driver advertises itself with mDNS | `src/main.rs:98-100`, `:153-185`; `src/server/mdns.rs:34-79`; `resources/driver.json:2`, `:11-13`, `:20-22`; v0.2.0 | D-DR-14 |
| The advertisement can be switched off and never stops the driver | `src/main.rs:98`, `:155`, `:182-184`; `src/util/env.rs:12-16`; `src/server/mod.rs:22-34`; `README.md` "Environment Variables"; PR 16 | D-DR-9 |
| The advertisement is made by one of two libraries chosen at build time | `src/server/mod.rs:6-16`; `src/server/mdns.rs:46-47`; `src/util/network.rs:4-19`; `src/server/zeroconf.rs:24-74`; `README.md` "Build"; v0.2.1, v0.3.0 | D-DR-15 |
| The driver logs to standard error at the level of RUST_LOG | `src/main.rs:45-46`, `:117`, `:133` | D-DR-16 |
| Messages of a Remote can be traced | `src/server/ws/mod.rs:46-53`; `src/server/ws/connection.rs:201-205`, `:433-437`; `src/configuration.rs:62-70`; `README.md` "Environment Variables" | D-DR-17 |

## packaging-release

Source locations of this section refer to commit `b86bce6`. "Release v0.20.0" and "the
development build" are the releases of this repository as they were on 2026-12-23
(`gh release view v0.20.0`, `gh release view latest`). "integration-androidtv" is its branch
`rust`.

| Requirement | Evidence | Disposition |
|---|---|---|
| The driver runs on the Remote and as an external driver | `README.md:9-10`; `README.md:177-179`; `docker/README.md:1-10`; `README.md:210-212` | D-PK-1, D-PK-8 |
| A release is a tag with the version of the package | `tools/git-tag.py:43-45`, `:48-77`, `:89-103`, `:142-152`, `:175-189`; `.github/workflows/build.yml:9-10`; `README.md:298-304`; `Cargo.toml:3`; the release commit `2b2c3a7` | D-PK-7 |
| The version of a build names its commit | `build.rs:29-51`, `:65-81`; `src/startup.rs:12-23`; `Cargo.toml:96-99` | D-PK-7 |
| A build with uncommitted changes or without a tag is told by its version | `build.rs:40-50`, `:53-63`, `:83-87`; `src/startup.rs:15-22` | D-PK-7 |
| The driver metadata holds the date of the release | `resources/driver.json:64`; `src/configuration.rs:83`; the release commits `2b2c3a7`, `41c7a35`, `0665e2c` (each changes `release_date`) | D-PK-9 |
| The driver is built for the Remote and for Linux x86-64 | `.github/workflows/build.yml:79-106`, `:138-159`, `:187-222`; `.cargo/config.toml:1-3`; `Cargo.toml:12-13` | D-PK-1, D-PK-5, D-PK-17 |
| The advertisement on the network is chosen when the driver is built | `Cargo.toml:31-35`; `README.md:218-239`; `.github/workflows/build.yml:106`, `:222` | D-PK-15 |
| A driver archive is named by version and target | `.github/workflows/build.yml:29`, `:33`, `:90-95`, `:128`, `:146`, `:168-173`, `:235`; release v0.20.0 | D-PK-2, D-PK-7 |
| A driver archive holds the executable and its version | `.github/workflows/build.yml:118-128`, `:224-235`; `src/configuration.rs:83` | D-PK-2 |
| The version file names the version and the time of the build | `.github/workflows/build.yml:126-127`, `:232-234` | — |
| The test tools are built for Linux, Windows and macOS | `.github/workflows/build.yml:246-323`; `Cargo.toml:22-29`, `:35`; `resources/home-assistant.json`; `README.md:253-254`; release v0.20.0 | D-PK-3, D-PK-5, D-PK-12 |
| ha-test checks the connection to Home Assistant from a computer | `src/bin/ha_test.rs:22-56`, `:131-152`, `:194`, `:219`; `README.md:248-271`; `resources/README.md:11-15`; v0.7.0 | D-PK-3 |
| The options of ha-test set the connection and the tracing | `src/bin/ha_test.rs:79-125`; `README.md:274-292` | — |
| voice-command sends a recorded voice command to Home Assistant | `src/bin/voice_command.rs:29-56`, `:58-103`, `:160-175`, `:223`; `Cargo.toml:26-29` | D-PK-3, D-PK-13 |
| A release tag publishes a release with all archives | `.github/workflows/build.yml:354-357`, `:432-448`; release v0.20.0 | D-PK-11 |
| The hash file lists the archives of a release | `.github/workflows/build.yml:31`, `:399`, `:436` | — |
| A change on the main branch publishes a development build | `.github/workflows/build.yml:5-16`, `:325-352`, `:391-430`; the development build | D-PK-11 |
| Nothing is published when the tests fail | `.github/workflows/build.yml:58-77`, `:81`, `:141`, `:249`, `:327`, `:357`, `:454` | D-PK-10 |
| A release publishes the container image | `.github/workflows/build.yml:28`, `:450-454`, `:504-509`, `:525-541`; `docker/README.md:3-10`, `:67-69`; core-simulator `docker/docker-compose.yml` (the service `integration-hass`) | D-PK-4 |
| The image runs the Linux executable of the release as an unprivileged user | `docker/Dockerfile:1`, `:11`, `:17-25`; `.github/workflows/build.yml:82`, `:457-487` | D-PK-4, D-PK-15 |
| The image keeps the configuration in the volume /config | `docker/Dockerfile:3-9`, `:23`; `docker/README.md:35-49` | — |
| The image is labelled with its version and revision | `docker/Dockerfile:27-38`; `.github/workflows/build.yml:489-497`, `:537-540` | — |
| The build uses one pinned compiler version | `rust-toolchain.toml:1-4`; `.github/actions/rust-setup/action.yml:70-73`; `Cargo.toml:5` | D-PK-10, D-PK-16 |
| The licences of the dependencies can be reported | `Cargo.toml:7`; `LICENSE`; `about.toml:1-22`; `about.hbs`, `about-markdown.hbs`; `README.md:306-319`; `CONTRIBUTING.md:65-69`; `.github/workflows/build.yml:108-116` | D-PK-6, D-PK-14 |
| Changed dependencies are checked for known vulnerabilities | `.github/workflows/audit-on-push.yml:1-39` | D-PK-6 |
