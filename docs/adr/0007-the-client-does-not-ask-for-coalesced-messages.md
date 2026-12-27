# ADR 0007 — The client does not ask Home Assistant for coalesced messages

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-27                                                                   |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Related**    | [ADR 0005](0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md) items 4 and 7, [WebSocket API: enable features](https://contributors.home-assistant.io/core/internals/websocket-api/#enable-features) |

## Context

A large Home Assistant installation sends many events. Since Home Assistant 2022.9 a client can
send `supported_features` with `coalesce_messages` after the authentication. Home Assistant then
joins the messages that wait for sending into one text frame, as a JSON array, where it sends one
frame for each message otherwise. A single waiting message is still sent as a JSON object. The
frontend of Home Assistant always asks for it.

The question was whether the driver should ask for it too, and whether it delays a state change.
The source of Home Assistant core (`homeassistant/components/websocket_api/http.py`, read on
2026-12-27) says:

- **It delays nothing.** Home Assistant collects waiting messages the same way for every
  connection, with the feature or without it: it sends on the next iteration of its event loop,
  waits one more iteration only while more messages arrive, and stops waiting at 256 messages.
  There is no timer. The feature only decides whether what waits is one frame or one frame for
  each message.
- **It saves the cost of a frame, not of a message.** For each message that is the header of the
  frame, a TLS record and probably a TCP segment and a read. The content is the same, and the
  driver parses each message as before, which is most of its work.
- **A frame is no longer one message.** When the Remote reads slower than Home Assistant writes,
  the messages wait in Home Assistant, up to 4096 before it drops the client, and the next frame
  holds all of them. With state changes of an estimated 1 to 2 KB each, that is a frame of several
  megabytes.

## Decision

1. **The client does not send `supported_features`.** A text of Home Assistant is one message, and
   a text that is no JSON object stays a fault of the protocol.
2. **The limit of size of the transport stays a limit of one message** (`max_frame_size_kb` in the
   settings, 5120 KB by default).

Reasons:

- With coalescing, a burst on a slow connection can give a frame above the limit of size. The
  connection then ends as failed, and the same can happen after the next attempt. Without it, the
  largest frame is the largest message, which is what the setting was made for.
- The Remote would hold and parse such a frame as a whole.
- With the Unfolded Circle component, Home Assistant sends the changes of the subscribed entities
  only, so little waits together.
- Without the component, the load is that the driver gets every state change of every entity.
  Coalescing packs that differently and does not make it less.

Alternatives considered:

- **Ask for it and read arrays.** A small change in the core of the client. Rejected for the
  reasons above: a few bytes for each message against a new way to lose the connection.
- **Ask for it and raise the limit of size.** Rejected: the limit would have to cover 4096
  messages of unknown size, on a device with little memory.

## Consequences

**Positive**

- The largest text the client has to take does not depend on how fast the Remote reads.
- Nothing to gate on the version of Home Assistant: before 2022.9 the request is not known.

**Negative / costs**

- One frame for each message, also in a burst.

**To look at again**

- When a measurement on a Remote shows that the frames, and not the messages, cost the time.
- The traffic without the component is better lowered where it starts: `subscribe_entities` with
  the subscribed entities lets Home Assistant filter and send short changes, where
  `subscribe_events` for `state_changed` sends all of them. That would be an OpenSpec change of
  its own.
