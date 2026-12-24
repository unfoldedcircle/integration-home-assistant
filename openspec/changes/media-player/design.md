# Design

## Context

### Current State Analysis

Measured against the implementation of `remote-entity`; line numbers are those of `crates/legacy/src`.

- **The entity** (`client/entity/media_player.rs:125-280`): a device class, features from the bits of `supported_features`, and seven that are always listed.
- **The attributes** (`:44-103`): the information on the media is `null` when Home Assistant gives none. Volume, mute, repeat, shuffle, source and sound mode are left out
  then. Home Assistant gives none of them for a player that is off.
- **The time of the position** (`client/clock.rs:26-120`): the difference of the two clocks is the smallest delay of the last 32 events. It is kept through a standby.
  A converted time is repeated as long as Home Assistant repeats its own.
- **The commands** (`client/service/media_player.rs:12-215`): 21 with a service, the others are refused.
- **Browsing** (`client/media_player_browsing.rs`, `client/model.rs:430-575`): Home Assistant gives a whole list, the driver takes the page out of it. Its answers are read
  leniently, and its errors are mapped to result codes. It has 10 seconds.

### What the SDK provides

A typed entity, and `MediaBrowser` for both requests. The time of an event is in `Event::StateChanged` of `ha-client`. The SDK differs from today in five places that were not
agreed yet and are questions below: a position always has a time (MP-2), an item needs a title (MP-3), a withdrawn value stays in the entity states (MP-4), an empty type is not
sent (MP-5), and texts are always texts (MP-6).

## Goals / Non-Goals

**Goals**: a Remote shows and controls a media player as with the released driver.

**Non-Goals**: groups of players (D-MP-1), a mute toggle (D-MP-2), the queue (D-MP-20, D-MB-14), images served by the driver (D-MP-16, D-MB-8), browsing of media sources
by their own request (D-MB-1, open).

## Decisions

### D1. A Remote is told changed features with its next request

`entity-catalog` tells a changed definition at once. For most entities that is rare. For media players it is not: in Home Assistant 2026.12 the features of Cast,
Spotify, DLNA, Denon and MusicCast players depend on the app, the input, or whether something is playing. A Spotify player without playback can only select its source. A Remote
would lose the controls for volume and playback with every stop, and get them back with the next start.

So the driver keeps the features it gave for a player, also over a standby, and takes the new ones when a Remote asks for the available entities, as today: when
features have changed, the catalog reads the whole list again for that request. With two Remotes the other one gets the new definition at that moment, since the SDK has one
definition for all. The attributes follow at once. The name and the device class of a player are told at once, as those of every entity. MP-1.

- Alternative: at once. Rejected as the default, since it differs from today where a user sees it.
- Alternative: every feature the player has ever had. Rejected: no Remote gets that today either.

### D2. One handler for commands and media, for every player

A player is always added with its browser, also without the feature for browsing: the SDK keeps the handler of the first list, and the feature can come later. A Remote
that browses a player without the feature gets the error of Home Assistant, as today.

### D3. Attributes

The information on the media is cleared first, and then set where Home Assistant gives it. The other attributes are left out when they are missing (ADR 0003 item 6). A position and
a duration are rounded to whole seconds. A text that Home Assistant gives as a number is taken as its digits; an entry of a list that is no text is left out.

### D4. The clock

`Clock` has the last 32 delays, and for each player the time of Home Assistant with the converted one. It belongs to the connector, not to a connection, as today: after a
standby the states come before the first event. The arrival of an event is the moment the driver reads it. The entry of a player goes with the player.

### D5. The address of the server

Images and thumbnails that are a path get the address of Home Assistant. It is that of the series of the connection, since a setup can change it. It is kept beside the
numbers and ranges for the commands, where the browser reads it.

### D6. Browsing

The two requests and the conversion of an item are taken over with their tests. The list is read and cut in the task the SDK runs the browser in, so that a long list does not hold
up the events. The driver leaves out what a Remote cannot show before it counts and cuts the page.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| A browse or search request | 10 seconds (SDK) | 408, and the answer that comes later is dropped |
| Its answer | The frame size limit | The connection ends and is made again, as today; the Remote gets 500 |
| Items of a page | 100 (SDK) | The first 100 |
| Delays of events | 32 | The oldest goes |
| Converted times | One for each player that is offered | — |

## Failure Mode Analysis

- [Home Assistant gives no `time_fired`, as with the component] → As today, the time of the position is passed on as it is (D-HA-5, D-MP-15).
- [A clock is set] → After 32 events the new difference counts, as today.
- [Events are read late, because the driver is busy or was suspended] → One late event does not matter, since the smallest delay counts.
- [Home Assistant gives a position without its time] → The SDK adds the time it got the position. MP-2.
- [A position or a duration that is negative or no number] → Cleared.
- [The connection ends while a Remote browses] → 500, as today. Not connected → 503.
- [Home Assistant sends a list that cannot be read, such as an item without an identifier] → 500 (D-MB-7).
- [An item with an identifier above 255 characters, for a Remote with firmware 2.15.0 or older] → The SDK leaves it out (D-MB-11).
- [An item with an empty type] → The SDK leaves the type out. When a request to browse or a `play_media` then has none, the driver sends an empty one, as today. MP-5.
- [Image addresses, identifiers and titles in a log] → Not logged: an image address has a token of Home Assistant.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: the unit tests of the released driver for attributes, clock, requests, items and errors; tests with the simulated Remote and `fake-ha`, which has media
to browse; both drivers side by side with generated players, commands and lists, and on a real Home Assistant, reading only. Device checks (tasks, group 5)
need a Remote and a player.

## Open Questions

Each has a default that this change follows. None blocks it.

- **MP-1, features of a player that change with its state.** Default: a Remote gets them with its next request for the available entities, as today (D1). Alternative: at
  once, as every other definition. This answers EC-4.
- **MP-2, a position without a time.** Today a Remote gets the position with the time `null`. The SDK adds the time it got the position. Home Assistant gives both for every
  player that sets the time; an integration can leave it out. Default: the SDK's way, there is no other.
- **MP-3, a browsed item without a title.** Today a Remote gets an empty title. The SDK refuses such an answer with 500. Known so far only for the children of an item, where
  a missing title (`null`) leaves the child out in both drivers. A child with an empty text as title is given today; the SDK leaves it out. Default: the browsed item gets its
  identifier as title, or that of the entity at the top level, and a child with an empty title is left out like one without. Alternative: 500 for the browsed item, or a change of the SDK.
- **MP-4, a player that is off.** The case of EB-1 with the most attributes: Home Assistant then gives no volume, source or sound mode. Today they are missing in the entity
  states; with the SDK these have the last ones. Default: as EB-1.
- **MP-5, an item with an empty type.** Some integrations give an empty `media_content_type`. Today a Remote gets the empty text and sends it back; the living spec asks for that.
  The SDK leaves an empty type out. Home Assistant gets the same from the driver in both cases: an empty type when a Remote sends none. Not checked is that a Remote
  plays an item without a type (task 5.3). Default: the SDK's way. Alternative: a change of the SDK.
- **MP-6, values of another kind.** Home Assistant passes on what an integration sets, such as a title that is a number. Today a Remote gets the number, with the SDK its
  digits as text (D3). In a list of sources or sound modes an entry that is no text is left out, today it is passed on. No such value was among the 40 players of the real Home Assistant
  that was read for this plan. Default: this.
