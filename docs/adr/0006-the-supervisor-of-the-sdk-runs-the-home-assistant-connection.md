# ADR 0006 — The supervisor of the SDK runs the Home Assistant connection

|                |                                                                              |
| -------------- | ---------------------------------------------------------------------------- |
| **Status**     | Accepted                                                                     |
| **Supersedes** | — (none)                                                                     |
| **Date**       | 2026-12-24                                                                   |
| **Deciders**   | integration-home-assistant maintainers                                       |
| **Amended**    | 2026-12-27, with the change `follow-used-entities`: item 2. "Connected" is reported when Home Assistant has accepted the token |
| **Related**    | [ADR 0003](0003-mirror-the-home-assistant-entities-in-the-sdk-registry.md) items 3 and 4, [ADR 0005](0005-the-home-assistant-client-is-a-crate-with-a-core-without-io.md) item 5, [migration plan](../sdk-migration/PLAN.md) change M5, dispositions D-CL-1, D-CL-4, D-CL-7, D-CL-8 |

## Context

ADR 0003 decided that Home Assistant is one hub of the SDK, connected while a Remote is awake. ADR 0005 decided that a client
is one connection, and that its owner makes the next one. Open was who decides when: the supervisor of the SDK, or a state
machine of the driver on the signals of the SDK, as the driver of today has one.

## Decision

1. **The supervisor of the SDK decides when to connect, to disconnect and to try again.** The driver has no state machine for the
   connection and sets no connection state by hand.
2. **The connect function is one connection of `ha-client`** from the attempt to the end. It reports "connected" when the connection
   is usable: authenticated. A confirmed source of state changes was part of it first, as in the released driver; but a command needs none,
   and waited for it after each wake-up. The states have their own wait (ADR 0003 item 8).
3. **Everything that belongs to a connection lives in the connect function** and ends with it: the reading of events, requests,
   subscriptions, voice sessions. The driver keeps between connections only what a later one needs, such as the address and the
   token of a series of attempts, and names it in the design of the change.
4. **Command handlers find the client of the moment** through the driver, and none while there is no usable connection. No handler
   keeps a client.
5. **The reconnect settings of the user are the retry policy.** Everything else about retrying is the SDK's.

Alternatives considered:

- **A state machine of the driver.** It could keep every detail of today, such as the delay before the first retry of a connection
  that lasted. Rejected: it repeats what the SDK has and tests, the handling of a suspended driver above all.
- **Let the transport reconnect.** Rejected with ADR 0005.

## Consequences

**Positive**

- A driver that is suspended and resumed is handled in one place, for every driver on the SDK.
- The connection code of the driver is one function and its configuration.

**Negative / costs**

- What the SDK does not offer needs a change there: a retry policy that changes while the driver runs, and a command that is read
  together with the wake-up. How soon entities are shown as unavailable is the SDK's decision, too.
- The state "a setup is needed" does not exist in the SDK and is reported as refused credentials.
