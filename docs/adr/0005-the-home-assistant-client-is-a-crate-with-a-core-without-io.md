# ADR 0005 — The Home Assistant client is a crate with a protocol core without I/O

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-23                                                                   |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Related**    | [ADR 0002](0002-move-the-driver-to-the-rust-integration-sdk.md) item 3, [ADR 0003](0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md), [migration plan](../sdk-migration/PLAN.md) change M3, baseline dispositions D-HA-1, D-HA-3, D-CL-7 |

## Context

The Home Assistant side of the driver of today is one Actix actor. It holds the connection, the
protocol of the WebSocket API, the messages of the Unfolded Circle component and the conversion
of entities and commands. Its rules of time, such as the heartbeat and the check for the
component, run on timers of the actor, so they are tested with real waiting, through the
controller of the driver, or not at all.

ADR 0002 decided that the client becomes a crate of its own on Tokio, without a dependency on the
SDK. This record decides how that crate is built, because the changes after it (the connection in
the driver, the entities, media, voice) are all written against it.

The WebSocket transport, `ucr-ws-client`, has a client for Tokio since its version 0.4.0. Its
policy for connecting, reconnecting and ping frames is a state machine without I/O of its own. On
the SDK, the connection of a hub is a function that the SDK calls for each attempt, with the
delays between attempts in the SDK.

## Decision

1. **The crate `ha-client` is the only code that talks to Home Assistant.** It depends neither
   on the SDK nor on the model of the Integration API. It gives a state as Home Assistant sent
   it: entity identifier, state, attributes. Converting belongs to the driver.
2. **Every decision of the protocol is in a core without I/O.** The core takes what happened
   and the current time, and returns what to do: texts to send, the close of the connection,
   results of requests, events. It says when it wants to be called next. It has no socket, task,
   timer, clock or random number, and a test of the crate keeps it so.
3. **A thin Tokio layer executes the core.** One task owns one connection and its state. It is
   asked through a handle and a bounded inbox, and reports through one bounded channel of events.
   States, changes of states and everything of a subscription go through that channel, in the
   order in which Home Assistant sent them; a request without such an order is answered to its
   caller. The layer holds no decision of the protocol.
4. **The transport is `ucr-ws-client`**: name resolution, TCP, TLS with the certificate
   authorities of the system, the WebSocket handshake, the limits of time and size, ping frames
   and the close handshake. The core does not repeat what the transport does.
5. **A client is one connection and does not reconnect.** It ends once, with a reason that says
   whether trying again makes sense. Its owner makes the next one; what outlives a connection is
   the owner's. In the driver the owner is the connection of the hub in the SDK.
6. **Identifiers are made in one place**, when a message is handed over for sending, so they
   rise in the order of sending.
7. **Every queue has a limit, and a slow reader slows Home Assistant down** instead of losing an
   event: when the owner does not take events, the client stops reading. A state change is lost
   only together with its connection, and the states are read again on the next one.
8. **Messages of later changes are added to this crate**, on its request and its subscription,
   each with its tests against the simulated Home Assistant.

Alternatives considered:

- **Convert the actor in place to a Tokio task.** Rejected: the rules of time would stay tied to
  timers and sockets, and the conversion of entities would stay in the client.
- **Let the client reconnect, with the policy of the transport.** It would keep the delays of
  today exactly. Rejected: the SDK then cannot see a lost connection, and the driver would report
  the state of the hub by hand.
- **A reconnect machine of its own in the core.** Rejected: the transport and the SDK both have
  one.
- **Drop the oldest events for a slow reader**, as integration-androidtv does for a TV. Rejected:
  a lost state change shows a wrong state until the entity changes again.

## Consequences

**Positive**

- The heartbeat, the check for the component, time limits and the order of identifiers are tested
  in milliseconds, without a server.
- The client is tested against the simulated Home Assistant without a driver and a Remote.
- The connection of the driver on the SDK is a short function: connect, wait for "usable", read
  the events until the end.

**Negative / costs**

- Two layers and the types between them for what is one actor today.
- The reconnect behaviour of the driver is no longer in the client: it is decided and tested
  with the connection in the driver (M5), with the differences D-CL-7 names.
- A reader that stays slow costs the connection. It must not wait for a request itself.
- The limits of the transport's own queues are not all in the hands of this crate.
