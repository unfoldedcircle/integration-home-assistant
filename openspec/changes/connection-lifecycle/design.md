# Design

## Context

### Current State Analysis

Measured against `7927088`; line numbers are those of `crates/legacy/src`.

- **Who connects** (`controller/handler/r2_event.rs:27-59`): a connect request, `exit_standby` with `disconnect_in_standby`, the
  end of a setup. The start of the driver and a Remote that only connects do not.
- **Who disconnects** (`controller/handler/ha_connection.rs:69-88`): a disconnect request, `enter_standby` with the setting, the start
  of a setup. A Remote that is gone does not.
- **One client** (`ha_connection.rs:90-125`): a connect request does nothing while a client exists. The client reconnects by itself,
  with the address and the token it was created with, until it is told to stop, the token is rejected, or the attempts
  are used up (`client/mod.rs:851-890`).
- **The device state** (`ha_connection.rs:28-67`) follows the events of the client.
- **Requests while not connected**: entity requests and commands are answered with 503 at once.
- **The new driver** (`crates/intg-hass/src/main.rs`) loads the settings, serves Remotes and has no connection.

### What the SDK provides

`IntegrationHandle::add_hub` gives a device that is *wanted* while a Remote is connected and awake. `Supervisor::run` calls a
connect function while it is wanted, reports the connection, tries again with a `RetryPolicy`, and releases the function
when no Remote is left. A command waits for a connection that is being made, 1.5 seconds at most. Requests for the
entities of a hub that was never loaded are answered with 503 and a code.

Compared with the settings of today: the same shortening by up to a fifth, the same 30 seconds after which a connection
counts as stable, and the delays and the factor can be set.

### What the SDK does not provide

| ID | Gap | Resolution |
|---|---|---|
| CL-5 | A command that is read together with the wake-up is refused instead of waiting: see below | An issue for the SDK, after approval. The driver behaves as the released one until then |
| CL-1 | The retry policy of a running supervisor cannot be changed, which a setup needs (M8) | Open question. It does not block this change |

Neither is worked around.

## Goals / Non-Goals

**Goals**: a connection that is there whenever a Remote is awake; the reconnect settings of the user; nothing sent to Home
Assistant that a user no longer expects.

**Non-Goals**: entities (M6), a setup (M8), more than one Home Assistant.

## Decisions

### D1. The supervisor of the SDK, no state machine of the driver

ADR 0006. The connect function is one connection of `ha-client`: connect, wait until it is usable, read its events until the end.
How it ends says what the supervisor does:

| End | For the SDK | Then |
|---|---|---|
| Released: no Remote is awake | `Ok` | Close with code 1000; connect again when a Remote is awake |
| Token rejected | `Unauthorized` | Only when a Remote asks |
| Address or token missing | `Unauthorized` | The same: CL-2 |
| Everything else | `Unreachable` | Again after the delay |

### D2. Usable means ready

`Link::connected` is called at the event `Ready` of the client: authenticated, and the source of state changes confirmed. This is
when the released driver reports `CONNECTED`. Commands wait until then. From then on, `HomeAssistant::client()` has the client;
it is taken back when the function ends, however it ends, so a command never reaches a connection that is over.

### D3. A series of attempts keeps its address and token

As today (D-CL-12). A series begins with the first attempt after a standby, a disconnect request or a rejected token, and goes on
over failed attempts and lost connections. The files of the Remote are read at its beginning. An attempt that the SDK gives up ends its
series. A standby can also fall between two attempts, when nothing of the driver runs: so a series remembers the releases of the hub
it has seen, and the next attempt starts a new series when there was one since.

### D4. The settings as the retry policy

`duration_ms`, `duration_max_ms` and `backoff_factor` go to the policy. The other two numbers come from the SDK, and a test states them,
so that a new version of the SDK cannot change them unnoticed. `attempts` is not used.

### D5. Limits of a connection as today

The larger of the two timeouts; `max_frame_size_kb` × 1024, without an overflow for a huge value; the certificate check off with the
setting or with `UC_DISABLE_CERT_VERIFICATION` as `true` or `1`; the tracing with `UC_HASS_MSG_TRACING` as `in`, `out` or `all`.

### D6. The log names the attempt

The SDK logs a failed attempt at info with the reason of the client; the driver adds the number of the attempt and the time since
the first one of the series. A successful one has the same numbers. So a log shows how often the first attempt after
a wake-up fails (EM-13).

The client and the transport log a failed attempt as well: five lines in all, two of them warnings. One, "Reconnection attempts
exhausted, giving up" of `ucr-ws-client`, misleads: the transport makes one attempt, and the SDK goes on. CL-8.

### D7. No trace records of the WebSocket library

`tungstenite` writes every frame to the log at the level trace, also the one with the access token. The feature
`max_level_debug` of the crate `log`, through which it logs, removes trace records when the driver is built, whatever `RUST_LOG`
says.

- Alternative: a filter through the SDK's log handle. It would have to be repeated each time a level is set, and a filter that
  names the library in `RUST_LOG` or a later log setting could replace it.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| Connections | One; the SDK runs one connect function at a time | — |
| An attempt | The larger timeout, 0 to 255 seconds | It failed |
| The delay between attempts | 100 ms to the maximum of the settings, at least 50 ms | — |
| Attempts | No limit while a Remote is awake, none otherwise | — |
| A command that waits | 1.5 seconds (SDK) | 503 |
| Commands that wait | 32 (SDK) | Refused |
| The close at a release | 5 seconds, 250 ms once a Remote is awake again (SDK) | The function is ended, which drops the connection |

## Failure Mode Analysis

- [Home Assistant restarts] → The connection ends and the first new attempt fails: the entities are unavailable from then on, and attempts
  follow without an end.
- [The host of Home Assistant is gone without a word] → After the heartbeat has noticed it, the first new attempt runs into its time
  limit, 6 seconds by default. The entities keep their old states until then, and a command is refused after 1.5 seconds. CL-3.
- [The first attempt after a wake-up fails, for example without a network yet] → The entities are unavailable until the next attempt, 1
  second later by default. Accepted for now (EM-13); the log counts it.
- [The driver is suspended before it has read the standby] → The SDK releases the connection when it reads it, also when the wake-up
  is there already, and connects again.
- [The driver is suspended with an open connection and the standby was handled] → There is no open connection then.
- [The command that wakes the Remote] → It waits for the connection, except in the case CL-5, where it is refused as today.
- [A command waits and the driver is suspended] → Its 1.5 seconds do not run while it is suspended. It can be sent after the
  wake-up, if it arrived within 1.5 seconds before the suspend and while the driver was connecting. A Remote enters standby
  after a time without use, so this is accepted.
- [A server that accepts and drops every connection] → The delays grow; they start over only after 30 seconds of connection.
- [A rejected token] → One attempt, then one for each connect request or wake-up. No loop that makes Home Assistant ban the Remote. A connect
  request that arrives during the attempt counts as well, today it does not: CL-7.
- [Settings a connection cannot be started with, such as a frame size of 0 in a stored file] → Logged as an error; nothing is sent. CL-6.
- [The connect function panics] → The SDK logs it and tries again after the delay.
- [The access token in a log] → No `Debug` output and no message shows it; D7 for the library below.
- [Several Remotes] → Connected while any of them is awake.

### A command that is read together with the wake-up (CL-5)

Measured with the SDK alone at `ecdbc15`: a supervised device, a standby, then `exit_standby` and a command that are both in the
socket when the driver runs, as after a suspend. The command is refused in 10 of 10 runs. With 1 ms between the two it waits
and is carried out, 10 of 10. The SDK takes both messages before its supervisor had a turn, and holds a command only from the
report `Connecting` on.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: unit tests for the settings and the variables; the driver in process with the simulated Remote of the SDK and
`fake-ha`. The tests of the released driver marked for this change in `ha-client`:

| Test of today | Here |
|---|---|
| A second connect request, a lost connection, a server that is back, an unreadable message, a message above the limit, a heartbeat without an answer | The same, seen by Home Assistant and by the state of an entity |
| A maximum delay below the first one | Unit test of the policy |
| The limit of attempts | Goes: more attempts than the limit |
| A rejected token | No further connection; a connect request tries again |
| A disconnect request while connected and while retrying | The same |
| Standby and wake-up | The same, also with `disconnect_in_standby` false |

Device checks wait for M6, which gives a Remote something to show.

## Open Questions

Each has a default that this change follows. None blocks it.

- **CL-1, needed for M8.** After a setup the new reconnect delays have to apply. The SDK takes them when the supervisor starts, and it
  runs until the hub is removed, which removes all entities. Options: (A) the SDK gets a way to set the policy of a running
  supervisor, an issue there; (B) new delays apply after a restart of the driver. Proposed: A.
- **CL-2, what a Remote gets while a setup is needed.** Today every request but a few is answered with 503 `SERVICE_UNAVAILABLE` and the
  text "setup required"; D-DS-11 decided to drop that for the behaviour of the SDK. The SDK has no state "not configured". Default
  here: `DEVICE_UNAUTHORIZED`, answered at once, since it is the only state that is not tried again by itself. Alternative: a state
  of its own in the SDK, which needs a new code in the Integration API.
- **CL-3, the first retry after a connection that lasted.** Today it follows after the first delay, 1 second. The SDK makes it at once (at
  least 50 ms) and then goes on with 1 second. This cannot be set. A Home Assistant that restarts gets one more attempt; a
  short loss of the network is over sooner. During that first attempt the entities keep their states, so a short interruption is not
  seen at all, and a host that does not answer is seen as unavailable only after the attempt has timed out, 6 seconds by
  default. Today the device state is `CONNECTING` at once. Default: the SDK's way.
- **CL-4, the dependency `log`** with `max_level_debug` (D7). It is in the tree already and adds no package.
- **CL-5, the SDK issue** for the command that is read together with the wake-up. A draft exists.
- **CL-6, settings a connection cannot be started with.** Today the driver reports `ERROR` and waits for a connect request. Here it
  looks again after each delay, without sending anything, with an error in the log each time. Default: this.
- **CL-7, a connect request while the token is being rejected.** The SDK makes one more attempt right after the rejection, since a Remote asked
  meanwhile; the released driver ignores a connect request while it connects. Home Assistant can ban an address after
  repeated failed logins, if that is configured. A Remote that wakes up and sends a connect request at once doubles their
  number. Proposed: an issue for the SDK. Default until then: the SDK's way.
- **CL-8, the misleading log line of `ucr-ws-client`** (D6). Proposed: an issue there.
