# Traceability

Where each baseline requirement comes from. Source locations refer to the driver at commit
`f880057` (`main`, 0.20.0 plus the `play_media` fix, `uc_api` 0.27.1 and the conversion of the
media position time). `#n` is an issue and `PR n`
a pull request of this repository; `vX.Y.Z` is the release whose changelog names the behaviour.
"Core-API" is the REST API of the Remote (`unfoldedcircle/core-api`, `UCR-core-openapi.yaml`) and
"Integration API" the API between a Remote and a driver, of the same repository;
"hass-unfoldedcircle" is the Unfolded Circle component for Home Assistant
(`JackJPowell/hass-unfoldedcircle`, `custom_components/unfoldedcircle`), all read on 2026-12-23.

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
| 100 reconnect attempts are read as no limit | `src/configuration.rs` (`LEGACY_RECONNECT_ATTEMPTS`, `check_cfg_values`) and its tests `reconnect_attempts_of_an_old_default_are_unlimited` and `user_configuration_of_an_early_version_is_read`, in the commit that fixed D-DC-1; v0.5.1 and #35 (the default became unlimited) | D-DC-1 |
| A stored value is used as it is stored | `src/configuration.rs:366-369`; defaults changed in v0.5.1 and #35 (`reconnect.attempts` 100 to 0) and in v0.7.0 and #47 (`connection_timeout` 3 to 6) | D-DC-1, D-DC-1a |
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
