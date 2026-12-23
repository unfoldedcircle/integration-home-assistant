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
| The driver declares that it takes connection data from the Remote | `resources/driver.json:3-8`; PR 60; Core-API `GET /auth/external` (the feature `auth.external_tokens`) | — |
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
