# Design

## Context

Current State Analysis against `sdk-migration` at `f2e0f69`. Paths without a crate are in
`crates/legacy/src/client/`.

**The client of today** is the Actix actor `HomeAssistantClient` (`mod.rs:57-130`). This change replaces
its connection and protocol; the conversion of entities and commands in the same type (`get_states.rs:95`,
`event.rs:32`, `service/mod.rs:42`) stays for M6 and M7.

- **Transport.** It owns an actor of `ucr-ws-client` v0.3.0 (`mod.rs:163-170`), which connects, reconnects
  with backoff and sends ping frames. `websocket_config` (`mod.rs:847-890`) maps the settings: the
  connection attempt is limited to the larger of `request_timeout` and `connection_timeout`; frame and
  message size are `max_frame_size_kb`; the reconnect delays, factor and attempt limit; the certificate
  check; ping frames with `ceil(timeout / interval)` missed pongs, at least 1.
- **A connection.** `Connected` of the transport resets the session and starts the heartbeat
  (`ws_handler.rs:94-108`). `reset_session` (`ws_handler.rs:156-182`) sets the identifier back to 0 and
  drops the open requests, subscriptions and voice sessions; the subscribed entities, the name and the
  language of the Remote stay.
- **Identifiers.** `new_msg_id` (`mod.rs:222-225`) counts from 1. A message gets its identifier when it is
  built and is sent at once (`mod.rs:569-593`); the states request takes its identifier after the
  component request was sent (`get_states.rs:59-64`, the fix of D-HA-1).
- **Authentication.** `auth_required` is answered with `auth` (`mod.rs:420-428`). `auth_invalid` reports
  the failure and closes with 1000 for good (`mod.rs:429-445`). `auth_ok` sends `unfoldedcircle/info` and
  starts the check for the component (`mod.rs:446-471`).
- **The component check** asks again every 5 seconds without an end (`mod.rs:212-213`, `mod.rs:784-825`),
  and before each request for states (`get_states.rs:60`, `get_entities.rs:59`). Its answer has one slot:
  a newer request replaces the one before (`mod.rs:615`). A failed answer subscribes to `state_changed`
  once (`mod.rs:311-315`); a successful one ends that subscription and subscribes with the component
  (`mod.rs:323-337`).
- **Usable.** `Connected` is reported when the component answered, when its entity subscription is
  confirmed, and when the own subscription is confirmed (`mod.rs:317-320`, `mod.rs:362-365`,
  `mod.rs:371-374`).
- **Requests with an answer** keep a `oneshot` sender in `open_requests` and wait 5 seconds (display list,
  translations, pipelines, a run: `entity_registry.rs:55-68`, `assist/call_pipeline.rs:69`) or 10 seconds
  (media). The table has no limit; an entry nobody waits for is removed 30 seconds later, with the next
  result (`mod.rs:827-830`). The states request has one slot and no time limit (`mod.rs:378`); a service
  call is sent and not waited for (`service/mod.rs:101-121`).
- **Failures.** A text that is no JSON object closes with 1007 (`mod.rs:271-277`), a binary message with
  1003 (`mod.rs:563-567`), a refused state subscription or states request with 1007 (`mod.rs:376`,
  `mod.rs:381`): each with a reconnect (`messages.rs:210-237`).
- **Heartbeat.** With ping messages a timer runs from the opening of the connection, also before the
  authentication. When it fires, a last `pong` longer ago than the timeout closes with 1000 and the reason
  `heartbeat timeout`; else a `ping` with an identifier is sent (`mod.rs:230-264`). Only `pong` counts
  (`mod.rs:472`).
- **Tracing** is the client's own: a sent message with `access_token` is logged with its type only
  (`mod.rs:577-584`).
- **Queues.** The mailboxes of the actors have no limit (`do_send`: `ws_handler.rs:52`, `event.rs:106`).
- **Order.** The states and the changes of states go to the controller from the same actor, in the order Home
  Assistant sent them (`mod.rs:378-400`, `event.rs:106`). The display list is asked for directly after the
  component request at `auth_ok`, before the connection is reported as usable (`mod.rs:446-471`).
- **Use.** The controller starts one client for each connection it starts
  (`crates/legacy/src/controller/handler/ha_connection.rs:123-135`) and closes it for a disconnect
  (`ha_connection.rs:84-86` there).
- **Tests.** 19 connection tests drive the controller with actor messages (`crates/legacy/tests/ha_connection.rs:368-710`).

**The transport**, `ucr-ws-client` at its tag `v0.4.0` (`984d50a`, paths in its crate `ucr-ws-client/`). It is
the first tag with a client for Tokio without Actix.

| What | It does | Where |
|---|---|---|
| Policy | A state machine without I/O for connect, reconnect and keep-alive. Unchanged since v0.3.0, the version of the driver of today, apart from comments | `src/core/mod.rs` |
| Connecting | One limit for name resolution, TCP, TLS, the WebSocket handshake and up to 5 redirects; addresses of a name are raced; `TCP_NODELAY` | `README.md` "Connecting" |
| Reconnect | `initial_backoff × factor^(n-1)`, up to `max_backoff`, shortened by up to 20 %; the count starts over after 30 s of connection. `max_reconnect_attempts(Some(0))` switches it off | `src/core/backoff.rs:26`, `src/config.rs:139-148`, `src/core/mod.rs:454` |
| Keep-alive | Ping frames only. Any received frame counts as the answer. After `max_missed_pongs` unanswered pings the connection is dropped without a close frame | `src/core/keepalive.rs` |
| Closing | `close(code, reason)`; the handshake ends in the background, at most `close_timeout`, 5 s | `src/client.rs:154`, `README.md` "Closing a connection" |
| Sizes | `max_frame_size`, `max_message_size`; a larger message drops the connection | `src/config.rs:150-169` |
| TLS | `rustls` with the trust store of the system (`rustls-platform-verifier`), or the TLS library of the system (`native-tls`); `danger_accept_invalid_certs`. The application installs the crypto provider | `README.md` "TLS" |
| Errors | `ConnectTimeout`, `Tls`, `Http { status }`, `Io { kind }`, `WebSocket`; the close code of the server, or `StreamEnded`, `KeepAliveTimeout` | `src/error.rs`, `src/handler.rs:21-46` |
| Events | A stream that holds 32 events. While it is full the client reads no further frame; its keep-alive timer goes on | `src/events.rs:16`, `src/driver.rs:158-195` |
| Sending | In the order of the calls. The queue of messages to write has no limit unless `max_send_queue` is set; the queue of requests of a handle has none | `src/net/connection.rs:81`, `src/client.rs:342` |
| Logging | The `log` crate. URLs without secrets, sizes instead of contents. Its message tracing logs a sent message unchanged unless a handler redacts it; the event stream has no such handler | `README.md` "Logging", `src/handler.rs:160` |
| Suspend | Timers do not run while the system sleeps. A connection that died meanwhile is noticed two to three ping intervals after the wake-up | `README.md:416` |
| Tests | A transport or a byte stream can be injected in its own tests only | `src/client.rs:291` |

**Home Assistant 2026.12.3** (paths under `homeassistant/`) and **hass-unfoldedcircle 2.3.6**.

- A request whose `id` is not above the last handled one gets `id_reuse`; this is checked before the
  command is looked up, and an unknown command is logged at info and does not count
  (`components/websocket_api/connection.py:300-315`).
- Without an `auth` message within 10 seconds it closes; it sends a WebSocket ping every 55 seconds
  (`components/websocket_api/http.py:48`, `http.py:105`). The first message has to be `auth`: anything else
  is answered with `auth_invalid` (`components/websocket_api/auth.py:85-94`).
- It ends a connection with 4096 waiting messages, or with more than 1024 for 10 seconds
  (`components/websocket_api/const.py:21-29`, `http.py:225-236`, `http.py:284-304`).
- Every user may subscribe to `component_loaded`, `state_changed` and `service_registered`; for
  `homeassistant_started` it takes an administrator (`auth/permissions/events.py:30-50`,
  `components/websocket_api/commands.py:206-212`).
- `component_loaded` with `data.component` is fired once for an integration, after its configuration
  entries were set up, also when their setup failed (`setup.py:602-626`). An entry that is not ready is
  tried again after 5, 10, 20 … seconds, at most every 10 minutes, without that event
  (`config_entries.py:146`, `config_entries.py:834`).
- The component registers its WebSocket commands when the first Remote is set up in Home Assistant, after
  that Remote was reached (`custom_components/unfoldedcircle/__init__.py:62-85`, `coordinator.py:77`,
  `websocket.py:252-257`). It registers its services at the end of each such setup (`__init__.py:296`).
  Commands that are registered later are known on an open connection (`components/websocket_api/connection.py:101-103`).
- A voice run is a subscription: `unsubscribe_events` with its `id` cancels it, and Home Assistant never
  removes it by itself. At its time limit `run-end` comes first, then `error` with the code `timeout`
  (`components/assist_pipeline/websocket_api.py:246-267`). Home Assistant ends the speech itself, with
  `stt-vad-end`, while the client still sends audio. A client that ends the audio first gets no
  `stt-vad-end`, unless the speech recognition finds the end itself
  (`components/assist_pipeline/default_pipeline.py:523-530`, `default_pipeline.py:571-613`).

**The SDK** at the pinned `ecdbc15`: a hub is connected by a function that connects once, reports
"connected", and returns when the connection is over; the supervisor runs it again with its retry policy
and does not retry after "unauthorized" (`crates/ucr-integration/src/supervisor.rs`, `src/hub.rs`). Its
log output takes the records of the `log` crate (`src/logging.rs:779`).

Tried in a throwaway copy on 2026-12-23:

| Tried | Result |
|---|---|
| The workspace with `ha-client` and the dependencies of the proposal, `cargo metadata` | `Cargo.lock` gets `ucr-ws-client` 0.4.0 and the crate itself; no version changes |
| `cargo tree` of the crate for both release targets | No `ring`, no `native-tls`, no OpenSSL |
| `rcgen` 0.14 without default features, with `aws_lc_rs` and `pem`, in `fake-ha` | Builds `rcgen`, `pem`, `yasna`; 13 packages more in the lock, 10 of them optional and not built |

`cargo deny` passes for the same copy, with the dependencies for tests, once the repository of `ucr-ws-client` is
an allowed git source. Not run: `cargo about`, and no code of the crate.

## Goals / Non-Goals

**Goals:**

- Every message on the wire as `home-assistant-connection` states it, with the one delta of this change.
- Every rule of time in the core, tested without a socket and without waiting.
- What M5 to M9 need from a connection, without building their messages now.

**Non-Goals:**

- Reconnecting, standby, the device state, entity availability: M5.
- Converting states and commands: M6, M7. The crate gives a state as Home Assistant sent it.
- Reading settings, environment variables or token files: M4, M10.
- Any change of `crates/legacy`.

## Decisions

### D1. The crate

`crates/ha-client`, a library, `publish = false`, with the lints of the workspace.

| Module | Content | Phase |
|---|---|---|
| `core::protocol` | Messages, identifiers, requests, subscriptions, authentication | 1 |
| `core::link` | The life of a connection: phases, heartbeat, closing, the reason of the end | 2 |
| `core::component` | The messages of the component, its check, the source of state changes | 4 |
| `core` (`mod.rs`) | The machine that joins the three | 3 |
| `config`, `error`, `client` | Settings of a connection, error types, the Tokio layer | 3 |

The core follows integration-androidtv: `handle(input, now) -> Vec<Output>` and `deadline() -> Option<Instant>`,
with `std::time::Instant` given by the caller. It has no socket, task, timer, clock or random number, and
uses neither `tokio` nor `ucr-ws-client`; a test of the crate reads the sources of `core/` and fails on
such a `use`.

- Alternative: one module for the whole core. Rejected: phases 1 and 2 could not run in parallel.

### D2. What the transport does and what the core does

| Concern | Owner | Setting of a connection |
|---|---|---|
| Name resolution, TCP, TLS, WebSocket handshake, redirects, their time limit | Transport | `connect_timeout` |
| Frame and message size | Transport | `max_message_size`, for both limits |
| Certificate check | Transport | `accept_invalid_certs` |
| Ping frames and their failure | Transport | `Heartbeat::PingFrames { interval, timeout }`, missed pongs as today |
| Close frame and close handshake | Transport, told by the core | — |
| Ping messages of the API and their failure | Core | `Heartbeat::Api { interval, timeout }` |
| Authentication, identifiers, requests, subscriptions, component | Core | token, name of the Remote, subscribed entities, driver version |
| Reconnect and backoff | Neither: D3 | — |

The owner computes the values as `websocket_config` does today; the mapping itself moves to M5 with the
settings. The transport is configured with `max_reconnect_attempts(Some(0))`, `connect_on_start(false)`,
no `max_send_queue`, since it gets one message at a time (D5), no write timeout and its own message
tracing off. Everything else keeps the default of the transport, as today: 5 redirects, 5 s to close, `TCP_NODELAY`.

The crate enables `rustls-platform-verifier` only. That is the backend of the driver of today
(`crates/legacy/Cargo.toml`): certificates are checked against the certificate authorities of the system,
so a certificate that works today works unchanged. `native-tls` would bring OpenSSL, which `deny.toml`
bans. The crypto provider is installed by the driver (`crates/intg-hass/src/main.rs:55-60`); a test
installs `aws-lc-rs` itself.

- Alternative: the core sends ping frames too. Rejected: the transport does it, with the rule the living
  specs state.
- Alternative: the transport's message tracing. Rejected: on its event stream it would log the access
  token.

### D3. One connection for a client, and no reconnect

`connect(config)` starts one attempt. The client is connecting, then usable, then ended, and it ends
once, with a reason:

| Reason | When | Try again |
|---|---|---|
| `Unreachable` with `Timeout`, `Tls`, `Http(status)` or `Io(kind)` | The attempt failed | yes |
| `Unauthorized` | `auth_invalid` | no |
| `Lost` with the close code of the server, an error, or the end of the stream | A connection ended that the client did not close | yes |
| `HeartbeatTimeout` | Pings stayed unanswered | yes |
| `Protocol` with what was wrong | D7 | yes |
| `Closed` | The owner closed it or dropped its handle | no |

A new connection is a new client. It counts identifiers from 1 and knows nothing of the one before, which
is what `home-assistant-connection` asks for. What outlives a connection is held by the owner and given to
each client: the address, the token, the settings, the name of the Remote and its subscribed entities.
"Try again" is advice: when and how often is the owner's.

Why: the driver of M5 connects a hub of the SDK, whose supervisor calls a connect function for each
attempt and owns the delays (D-CL-7: the reconnect settings go to the retry policy of the SDK). A client
that also reconnected would hide a lost connection from it. integration-androidtv is built the same way.
The living requirements on the reconnect delays stay those of the driver and are M5's.

- Alternative: the transport reconnects, as today. It has exactly the delays of today, since its policy is
  unchanged since v0.3.0. Rejected for the driver: two retry loops, or a driver that reports the
  connection of the hub by hand. It stays possible later with three settings and a reset of the session
  in the core.
- Alternative: an own reconnect machine in the core. Rejected: a third copy of a policy the transport and
  the SDK both have.

### D4. The two halves of the core

Phases 1 and 2 are written at the same time; this is their seam.

`core::protocol::Session` knows one authenticated dialogue:

- `on_text(text, now)` returns what the message was: `AuthRequired`, `AuthOk { ha_version }`,
  `AuthInvalid { message }`, `Pong`, `Result { id, outcome }` for a known request, `Event { id, event }` for a
  known subscription, `Ignored`, or `Unreadable`.
- `auth(token)`, `ping(now)`, `request(type, fields, now, timeout)`, `subscribe(type, fields, now, timeout)`,
  `unsubscribe(id, now, timeout)`, `send(type, fields)` for a message whose answer nobody waits for: each
  returns the text to send, with the next identifier, and what the caller needs to recognise the answer.
- `expire(now)` returns the requests whose time is over; `deadline()` the next such time; `end()` every
  open request and subscription.

`core::link::Link` knows the life of a connection and nothing of JSON:

- Inputs: `Opened`, `Authenticated`, `Usable`, `Rejected`, `Pong`, `Fault(ProtocolError)`, `CloseRequested`,
  `AttemptFailed(error)`, `Ended(reason of the transport)`, `Tick`.
- Outputs: `SendPing`, `Close { code, reason }`, `Report(phase)`, `End(reason)`, which also stops the transport.

`core::Machine` (phase 3) feeds the events of the transport and the commands of the handle to both and
turns their outputs into `Send(message)`, a text or audio, `Close`, `Resolve { ticket, result }` for every
command, `Emit(event)` for everything whose order matters (D6, D9), and `End(reason)`, the last one, which
also says to stop the transport. The layer tells it when a message is written, and only then it returns the
next one (D5). What the time has brought is done with every input and not only with a `Tick`: on a busy
connection the tick could be late without an end.

### D5. Identifiers, requests and time limits

- One counter for a connection, `u32`, the first identifier 1. A message gets its identifier in the call
  that returns its text, and the texts are handed to the transport in that order. No
  other place makes an identifier, so identifiers rise in the order of sending (D-HA-1). A test sends
  from many tasks at once and checks the order at `fake-ha`, which answers `id_reuse` otherwise.
- **What waits to be sent waits in the core.** The transport gets one message at a time: `send_text` and
  `send_binary` of it resolve when the message is written, and the next one follows then. At most 256 messages
  wait, in their order; one more is refused with `Busy`. The few messages the client sends for itself, such as
  a subscription, are added also then: a refused one would leave a connection that does not work.
- **A `call_service` that waited 5 seconds is dropped**, with a warning in the log that names the service and the
  entity, not the data (HC-9). It is never sent late from this queue. Its identifier is left out, which Home
  Assistant accepts: identifiers have to rise, not to be complete. No other message is dropped, and the
  connection stays; whether it is dead is decided by the heartbeat, as today. The message that is being written
  cannot be taken back.
- When the owner closes, what waits is handed over before the close frame, as today; the transport limits that
  to the 5 seconds of its close. So a call given just before a standby is not lost. If Home Assistant takes no data
  at that moment, a call can arrive up to 10 seconds after it was given; today there is no limit but the close. When the client ends the connection itself (a rejected token, a protocol error,
  the heartbeat), what waits is dropped.
- At `u32::MAX` the connection ends as `Protocol`; the next one counts from 1. Unreachable in practice.
- A request of the handle has a time limit that the caller names; there is no default, and M3 invents no
  limit for a message that has none today. When it is over, the caller gets `Timeout`, the entry is
  removed and the connection stays. A late answer has an unknown `id` and is ignored.
- `result` with `success` true resolves with `result`; anything else with `Failed { code, message }` from
  `error`, with empty texts when they are missing.
- At most 64 requests wait at a time; one more is answered `Busy` at once. This replaces the table without
  a limit and its sweep after 30 seconds.
- When the connection ends, every open request resolves with `ConnectionEnded` and every subscription is
  gone. Nothing is repeated.
- A message whose answer nobody waits for (`call_service`, the heartbeat `ping`, the unsubscriptions of the
  component) leaves no entry: its result is ignored as that of an unknown `id`, as today.
- The requests of the client itself keep one slot each, as today: the component request, the states request,
  the state subscription, the two subscriptions of the component. They have no time limit, as today.

### D6. Subscriptions and voice

A subscription is a request whose `id` stays known after its result. The owner names it with a `Key`, which it
takes from the handle **before** it subscribes. Everything of the subscription comes on the event channel as
`Event::Subscription { key, what }`: `Started`, or `Refused` with the error, then each event as Home Assistant
sent it. So `run-start` cannot arrive before the owner knows whose it is, which a result on a way of its own
would allow. A subscription ends when the owner calls `unsubscribe(key)`, which sends `unsubscribe_events`, or
`forget(key)`, which sends nothing, or with the connection. The client never ends one by itself, and dropping a value sends nothing. At most 16 at a time;
one more is answered `Busy`.

This is all M9 needs for a voice run, and it is tested here with the run of `fake-ha` and plain JSON. What
the client must not get wrong:

- A run is `subscribe(key, "assist_pipeline/run", …)`. A refused run is `Refused`, with the code of Home
  Assistant such as `pipeline-not-found`.
- The events are delivered after `run-end` as well: at a time limit `error` follows it. Only the owner
  knows when a run is over.
- Audio is `send_audio(handler, data)`: one binary message, the byte `handler` followed by the data. The
  number comes from `runner_data.stt_binary_handler_id` of `run-start`, which the owner reads. The end of
  the audio is a message with that byte alone.
- Nothing in the client waits for `stt-vad-end`, and it does not stop audio after it: Home Assistant
  ignores what comes later.
- Home Assistant keeps a run as a subscription until the connection ends. The driver of today never
  unsubscribes; whether the new one does is M9's, with `unsubscribe` or `forget`.

`send_audio` does not wait: when the inbox or the queue of waiting messages is full it returns `Busy` and the chunk is
not sent (D-VA-10: audio is not kept).

### D7. The life of a connection

1. **Connecting.** The layer asks the transport to connect. A failed attempt ends the client as
   `Unreachable`.
2. **Opened.** The heartbeat counts from here, as today. `auth_required` is answered with `auth`.
3. **Authenticated**, at `auth_ok`. The component request is sent (D8), then
   `Event::Authenticated { ha_version }` is reported. From here on requests of the handle are sent; before,
   they are answered `NotReady`. The driver needs this for the display list, which it asks for directly after
   `auth_ok`.
4. **Usable**, reported once as `Event::Ready { component }`: when the component answered, or when the own
   subscription to `state_changed` is confirmed.
5. **Ended**, reported as the last event, `Event::Ended(reason)`.

What ends a connection, with the close frame the client sends:

| Cause | Close | Reason |
|---|---|---|
| `auth_invalid` | 1000 | `Unauthorized` |
| A text that is no JSON object | 1007 | `Protocol` |
| A binary message | 1003 | `Protocol` |
| The subscription to `state_changed` or a states request is refused | 1007 | `Protocol` |
| A due ping message, and the last `pong` or the opening longer ago than the timeout | 1000, `heartbeat timeout` | `HeartbeatTimeout` |
| Ping frames unanswered | none, dropped by the transport | `HeartbeatTimeout` |
| The owner closes, or drops every handle | 1000 | `Closed` |

A message of an unknown type, a `result` or an event with an unknown `id`, and a failed result of any other
request do not end it.

**Ping messages**, as today with one difference: a tick every `interval` after the opening. At a tick, if the timeout
is above 0 and the last `pong`, or the opening, is longer ago than it, the connection ends. Else a `ping`
is sent, after `auth_ok`. Only `pong` counts. A ping that cannot be queued counts as sent. An interval of 0 is
`Heartbeat::Off`: no tick. The difference: a tick before `auth_ok` sends no `ping`, since Home
Assistant could answer it with `auth_invalid` and a good token would count as rejected (HC-3). The timeout still
counts from the opening, so a silent peer is noticed as today. Only when a ping was left out, `auth_ok` counts as
a sign of life: otherwise a slow authentication would end a healthy connection at the next tick.

Nothing limits the time from the opening to "usable" except the heartbeat, as today (HC-4).

### D8. The component

The messages and their order are those of today (`home-assistant-connection`). `core::component` holds the
name of the Remote, its subscribed entities, the version of the driver and whether the component is found.

- After `auth_ok`: `unfoldedcircle/info`.
- Failed, and no own subscription yet: `subscribe_events` for `state_changed`; then, new, `subscribe_events`
  for `component_loaded`, once.
- Succeeded: the component is found. `unsubscribe_events` for the own subscriptions that exist; then
  `unfoldedcircle/event/configure/subscribe` and `unfoldedcircle/event/entities/subscribe`, each after the
  unsubscription of one that exists. `Event::ComponentFound` when this happens on a connection that was
  usable already, so that the owner can read the states again.
- `set_remote_name` and `set_subscribed_entities` of the handle renew the subscriptions as the living
  requirements say, and only on a connection with the component (D-HA-2). They are accepted in every phase, also
  before `auth_ok`: without the component they are kept for the moment it is found. They are refused only when
  a subscription has to be renewed and the queue is full; then nothing has changed.
- `get_states(key, entity_ids)`: while the component is not found, `unfoldedcircle/info` first; then
  `unfoldedcircle/entities/states` with the identifiers and the name, or `get_states`, chosen by what is
  known at that moment, as today. A successful answer without a list is logged and is no event. The answer
  is `Event::States { key, states }`, a list of `EntityState { entity_id, state, attributes }`, on the event
  channel **in the order in which Home Assistant sent it**. On a way of its own it could be read after a newer change of a state, and the old state would stay
  on the Remote until the entity changes again. A newer request replaces one that waits, as today;
  the owner gets `StatesReplaced { key }` for the older one, so that nobody waits for its answer.
- An event of a state subscription becomes `Event::StateChanged` with `entity_id`, `state`, `attributes` and
  `time_fired`; it is dropped without a new state, with an empty state or without a dot in the identifier.
  An event of the configuration subscription becomes `Event::ComponentEntities` with its list of states.

**When the request is repeated** (D-HA-3, HC-2), while the component is not found:

1. before each states request, as today;
2. when an event of `component_loaded` names `unfoldedcircle`;
3. 5, 10, 20, 40, 80, 160 and 320 seconds after the request before, counted from the first one: seven
   times in about 11 minutes, then no more. These times are fixed by the first request: one for the reasons 1
   or 2 neither moves the next repeat nor counts as one.

Today that is 127 requests in the same 11 minutes, and 720 in every hour after. Item 2 covers a Home
Assistant that is still starting when the driver connects, and a component that is installed and set up
while it is connected. Item 3 covers what has no event: the component registers its commands only once
a Remote was reached, and Home Assistant retries that at most every 10 minutes. The last repeat is later than
that, and each wake-up of the Remote makes a new connection with a new series (M5). Item 1 covers the rest.

### D9. The API, and what comes later

Names may change in the implementation.

| Call | Message | Used by |
|---|---|---|
| `connect(config) -> Result<(HaClient, Events), ConfigError>` | The connection. An error is a setting the transport refuses, without an attempt | M5, M8 (the check of the setup) |
| `get_states(key, …)`, answered on `Events` | `get_states`, `unfoldedcircle/entities/states` | M6 |
| `call_service(domain, service, entity_id, data)` | `call_service`, not waited for (ADR 0003 item 5) | M7 |
| `set_remote_name`, `set_subscribed_entities` | The subscriptions of the component | M6 |
| `request(type, fields, timeout)` | Any request with a result | M7b, M7d, M9 |
| `subscribe`, `unsubscribe`, `forget`, `send_audio` | D6 | M9 |
| `new_key()` | None: the key for `get_states` and `subscribe` | M6, M9 |
| `close()`, `closed()` | Close 1000; wait until the task is gone | M5, M10 |

`get_states`, `call_service`, the setters, `subscribe` and `send_audio` return when their message has its place
in the queue, or with the error if it was refused; a refused `subscribe` has no event. `request` and
`unsubscribe` wait for the result of Home Assistant, within a limit that the caller names.

`HaClient` is cheap to clone. `Events` is the one receiver of `Authenticated`, `Ready`, `ComponentFound`,
`States`, `StatesReplaced`, `StateChanged`, `ComponentEntities`, `Subscription` and `Ended`, in the order they
happened. Only
`request` answers its caller directly: for what has no order towards the events, such as the display list, the
pipelines and media.

Later changes add typed messages on `request` and `subscribe`, each with its tests against `fake-ha`: the
display list and the translations with M7b, browsing and searching with M7d, the pipelines and a run with
M9. When they are sent, such as the display list after `auth_ok`, is decided by the driver, not by the
client. The time of arrival of an event, which the clock difference of the media player needs, is taken by
whoever reads `Events`; if the queue makes that too late, M7d adds it to the event.

- Alternative: every typed message now. Rejected: built before the change that knows what it needs.

### D10. The Tokio layer

One task owns the machine, the handle of the transport and its event stream. It waits for, in this order:
a close or the end of the owner, a request of the handle, the end of a write, a free place for an event, an
event of the transport, the deadline of the machine. It gives each to the machine and executes the outputs.

- **Inbox**: 64 requests of the handles. A call waits for a free place; `send_audio` does not.
- **Events**: a channel of 64 to the owner. An event that does not fit stays with the task, and the task
  takes no further event of the transport until it fits; requests and the deadline go on. So a slow owner
  slows Home Assistant down and loses nothing. If it stays slow, the heartbeat fails or Home Assistant ends
  the connection, and the owner reads the states again on the next one, as after every connect. An event that
  comes from the owner or the time and not from the transport, a replaced states request or a subscription that
  timed out, waits with the task as well; a new one of both is `Busy` while 16 events wait there, so that they
  cannot become more and more.
- **A dead connection while nobody reads**: the reason of the end is an event of the transport, which is not
  taken then. So a failed write ends the connection at once while events wait, and the `ping` messages notice a
  silent server. With ping frames or without a heartbeat, and with nothing to send, the end is noticed when the
  owner reads again.
- **Rule for the owner**: the code that reads `Events` does not wait for a `request` or an `unsubscribe` itself.
  With a full channel the task does not read the answer either, and the request only ends with its time limit. The
  rustdoc of `Events` and of `request` says so. The states and the subscriptions do not have this problem,
  since their answers are events.
- **Results** of `request` go through a `oneshot` of each call and never wait.
- **End**: after `End` the task stops the transport and ends. The close handshake goes on in the
  transport, at most 5 seconds. `close()` returns at once; `closed()` waits for the task, not for
  the handshake. When every `HaClient` is dropped, or `Events` is, the task closes with 1000 as at `close()`:
  without a reader nobody would learn of a change or of the end.
- **`Ended`** needs no place in the channel: it has one of its own and is given after the events that fitted. So
  the task can end while nobody reads. An event that had no place when the connection ended is dropped.
- The layer holds no decision: a second test reads `client.rs` for the absence of `Instant::now()` outside
  the one place that feeds the machine.

Its tests use `fake-ha` over the loopback interface in real time with short settings, as the tests of
today do: the transport takes an address only, so paused Tokio time is for the core.

### D11. Logging

`tracing`, with the address without user, query and fragment. The token type has no `Debug` or `Display`
that shows it. With `trace_outgoing` a sent text is logged at debug, a message with `access_token` with
its type only and a binary message with its size only; without it the type of each sent message is logged at
debug, as today. The end of a connection is an error after a failed heartbeat or a protocol error, a warning after
a failed attempt, read or write, and else an information, as today. With `trace_incoming` a received text is logged. The owner
sets both from `UC_HASS_MSG_TRACING` (M10).

The client sees to its own log only. `tungstenite`, below the transport, writes every sent frame with its content
to the `log` crate at trace, also the `auth` message. The driver has to keep the target `tungstenite` above
trace, whatever level a user chooses (M10).

### D12. `fake-ha` and the tests of today

`fake-ha` gets `load_component(name)`, which sends `component_loaded` to its subscriptions, apart from
`set_component`, so that a test can make the commands appear with and without the event; and
`FakeHaBuilder::tls()`, a listener with a self-signed certificate made for the test (HC-6).

The 19 tests of today, by where they go:

| Test of today | Here | M5 |
|---|---|---|
| `connect_authenticates_and_reports_connected` | `Ready` after the confirmed subscription | — |
| `second_connect_request_does_not_open_a_second_connection` | — | yes |
| `lost_connection_is_reconnected_with_a_new_session` | Ends as `Lost`; a second client counts from 1 | the reconnect |
| `unreachable_server_is_retried_until_it_is_back` | Ends as `Unreachable` | the retries |
| `reconnect_delay_above_its_maximum_still_connects` | — | yes |
| `reconnect_attempt_limit_ends_in_error_state` | — | goes with D-CL-8 |
| `invalid_token_ends_in_error_state_without_reconnecting` | `Unauthorized`, the token once, close 1000 | no retry |
| `invalid_message_closes_the_session_and_reconnects` | Close 1007, `Protocol` | the reconnect |
| `fragmented_message_within_the_size_limit_is_accepted` | yes | — |
| `fragmented_message_above_the_size_limit_drops_the_connection` | Ends as `Lost` | the reconnect |
| `disconnect_request_closes_the_connection_for_good` | Close 1000, `Closed` | — |
| `disconnect_request_stops_a_running_reconnection` | `close()` while connecting | the retries |
| `standby_disconnects_and_wakeup_reconnects` | — | yes |
| `api_heartbeat_pings_are_sent_and_keep_the_connection` | yes | — |
| `unanswered_api_heartbeat_reconnects` | Close 1000 `heartbeat timeout` | the reconnect |
| `ping_frame_heartbeat_keeps_the_connection_without_api_pings` | yes | — |
| `message_ids_increase_when_the_component_appears_on_an_open_connection` | yes | — |
| `component_messages_are_not_sent_without_the_component` | yes | — |
| `subscribed_entities_are_sent_to_the_component` | yes | — |

New here: the component check of D8 with a clock given to the core; a silent server with ping frames;
close codes of the server; a rejected token after a changed token; requests that time out, fail, are too
many, or wait when the connection ends; a full event channel; a subscription with the voice run of
`fake-ha` (D6); the certificate check with and without `accept_invalid_certs`; `close()` in every phase.

## What the SDK and the transport do not provide

The SDK is not used by this crate. For the transport:

- **A request queue without a limit** (`src/client.rs:342`), against the rule that every queue has one. The
  layer makes at most one request for each of its own bounded inputs, and the transport takes requests
  before anything else and never waits for the socket in between. Accepted (HC-7).
- **No byte stream for a test** (`src/client.rs:291`): no gap for the driver; D10 says how it is tested.
- **No redaction on the event stream**: not used (D2).
- **An oversized message has no error of its own**, it is a `WebSocket` error with a text. The client
  reports `Lost` with that text. A user sees the reason in the log, as today.

Nothing is worked around.

## Bounds

| What | Limit | When exceeded |
|---|---|---|
| One received message | `max_message_size`, by default of the settings 5120 × 1024 bytes | The transport drops the connection: `Lost` |
| A connection attempt | `connect_timeout` | `Unreachable(Timeout)` |
| Inbox of the task | 64 | A call waits; `send_audio` answers `Busy` |
| Events to the owner | 64, and 32 + 32 in the transport | No further message is read (D10) |
| Messages waiting to be written | 256 | The call answers `Busy`; a ping counts as sent |
| The wait of a `call_service` in that queue | 5 s | Dropped, with a warning |
| Requests waiting for a result | 64 | `Busy` |
| The wait of a request | The limit the caller names | `Timeout`; the connection stays |
| Subscriptions | 16 | `Busy` |
| Identifiers | `u32` | The connection ends (D5) |
| Repeats of the component request | 7 in 635 s for a connection, plus events and states requests | — |
| Close handshake | 5 s, in the transport | The connection is dropped |
| Requests of the layer to the transport | No number: see above | — |

The memory of waiting messages is a count times the message size, as today. A states answer of a large
installation is one message (D-EC-15).

## Risks / Trade-offs

Failure Mode Analysis of the connection:

- [The name does not resolve, the host refuses, or does not answer] → The attempt ends within
  `connect_timeout` as `Unreachable` with the kind of the error; the owner tries again.
- [The certificate is rejected] → `Unreachable(Tls)`, tried again as today. The kind lets the setup of M8
  say why.
- [Wrong path or a proxy that answers with a status] → `Unreachable(Http(status))`, tried again as today.
- [The connection opens and nothing follows] → Today and here: the heartbeat ends it after two to three
  intervals, never without a heartbeat.
- [Home Assistant rejects the token] → One `auth`, close 1000, `Unauthorized`, no further message. The
  owner does not try again by itself (D-CL-10).
- [The token is changed or revoked while connected] → Home Assistant closes the connection: `Lost`. The
  next client gets the token in effect from its owner; a rejected one ends as above (D-CL-12).
- [The peer goes silent] → Ping messages: ended when a ping is due after the timeout. Ping frames: after
  the missed pongs. No heartbeat: not noticed, as today (D-CL-16).
- [The connection is half open: the peer is gone without a close] → As a silent peer; a failed write ends
  it earlier as `Lost`.
- [The device is suspended and wakes up] → The timers stop while it sleeps and go on afterwards. Home
  Assistant has closed a connection that missed its ping. The first write after the wake-up, at the latest
  the next ping, ends it as `Lost`; without an answer at all the heartbeat does. The driver closes the
  connection before a standby and starts a new client at the wake-up (ADR 0003 item 4, M5).
- [Home Assistant restarts] → A close frame or the end of the stream: `Lost`. The next client can meet a
  server that is still starting: the component is found later (D8), and what its states are worth then is
  M6's.
- [Close codes of the server] → Reported in `Lost`; none changes the advice to try again, as today.
- [A message above the size limit] → The transport drops the connection: `Lost`. A server that sends it
  again and again is tried again and again, as today (D-EC-15).
- [A text that is no JSON object, or a binary message] → Close 1007 or 1003, `Protocol`.
- [A message of an unknown type, or without a type] → Ignored.
- [An identifier is used twice] → Cannot happen: one counter, one sender (D5). An `id_reuse` of Home
  Assistant is the failed result of that request.
- [The owner does not take events] → D10: nothing is lost before the connection is; then `Ended` is the
  last event and the states are read again. Without `ping` messages and without something to send, the end is
  noticed only when the owner reads again.
- [The reader of the events waits for a `request` itself] → Against the rule in D10. Once the channel is full
  the request ends with `Timeout`, and the reader goes on: a delay, not a standstill for good.
- [The network is lost for a while and comes back] → What the operating system has taken is delivered late, as
  today (HC-9); what waited in the queue of this crate for 5 seconds is not sent.
- [A state changes while the states are read] → The list and the changes come in one order (D8), so the last
  one read is the newest.
- [Home Assistant does not read] → Messages wait; service calls are dropped after 5 seconds. When the queue is
  full, calls answer `Busy`. With ping messages the
  missing `pong` ends the connection. With ping frames a peer that still sends is not noticed, as today.
- [The owner closes while connecting] → The attempt is cancelled, `Ended(Closed)` follows, the task ends,
  no socket is left.
- [The owner drops the handles without closing] → As `close()`.
- [The subscription of the component is refused] → Logged; the connection stays without changes of
  entities, as today (`mod.rs:355-360`).
- [The component commands appear without an event after the last repeat] → Found with the next states
  request or the next connection. Until then the driver works without the component, as it does today for
  up to 5 seconds.
- [The access token in a log] → D11; a test logs at trace with both tracing switches and searches the
  output for the token.

Trade-offs:

- [The crate cannot reconnect] → The owner does. The tests of today about retrying are M5's.
- [The simulation is wrong about `component_loaded`] → Its form comes from the source of Home Assistant; a
  check against a real server is a task.

## Results

**A real Home Assistant** (2026.12.2, without the component, reading only): `unfoldedcircle/info` is answered with
`unknown_command`, `subscribe_events` for `component_loaded` is confirmed, and so is `unsubscribe_events` for it.
The token was one of an administrator. That other users may subscribe is known from the source only
(`auth/permissions/events.py:30-50`); a refusal would not end the connection, and the repeats would find the
component.

**Differences from the driver of today** that came up while building, besides the decisions below:

- When two answers to the component request fail before the own subscription is confirmed, the driver of today can
  subscribe to `state_changed` twice. The client subscribes once, as the living spec says.
- A ping that was left out before `auth_ok` (D7): `auth_ok` counts as a sign of life then.
- Only the log differs: a text that is no JSON is logged without its content, an answer to a states request without a
  list and states that are left out are a warning.

## Migration Plan

Nothing is released with this change: no crate of a release depends on `ha-client` before M5. Rollback is
the removal of the crate.

**Verification target:** unit tests of the core with a given clock; the crate against `fake-ha`, with the
tests of D12; `cargo deny` with the new dependency; one read-only check of `component_loaded` against a
real Home Assistant, with a user that is no administrator. No device check: no driver uses the crate yet.

## Open Questions

Decided by the maintainers on 2026-12-23:

| Id | Question | Decision |
|---|---|---|
| HC-1 | Who reconnects | The SDK. A client is one connection (D3); the plan is worded accordingly |
| HC-2 | How a component is found that becomes available later (D-HA-3) | The event `component_loaded`, before each states request, and seven repeats that end (D8). Not chosen: events only, which misses a component whose Remote was not reachable when Home Assistant started; repeats without an end; the event `service_registered`, a detail of the component |
| HC-3 | A `ping` before `auth_ok` | None (D7) |
| HC-4 | A limit from the opened connection to "usable" | None, as today (D7) |
| HC-5 | The dependencies of the proposal | Approved |
| HC-6 | `rcgen` and `tokio-rustls` for TLS tests | Approved |
| HC-7 | The request queue of the transport has no limit | Accepted, with the reasoning above |
| HC-8 | A limit for messages Home Assistant does not take | Yes: 256 messages, 64 waiting requests. What waits is also dropped after a certain time: HC-9 |
| HC-9 | How a late command is prevented | In the queue of this crate only: a command that waited 5 seconds is dropped (D5). The TCP connection stays as it is today: what the operating system has taken can arrive late |

**The measurement behind HC-9.** Without an answer of the network the operating system takes the messages, and for
the driver they are sent. A TCP connection on Linux whose network was cut for 8 seconds, with a message of 200
bytes every 0.2 seconds during the cut: all 40 arrived at once afterwards, the oldest 13.4 seconds old; when the
connection was closed after 4 seconds, all 20 written until then. With the socket option `TCP_USER_TIMEOUT` of 4 seconds none arrived.

The option is not used. No source was found that recommends it for WebSocket clients, gRPC uses it with 20 seconds
and warns of low values on networks that lose packets, and it could end connections that survive a short cut
today. No report of late commands is known. The measurement is kept here in case one comes.
