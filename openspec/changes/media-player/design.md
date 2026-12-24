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
part of the agreed differences and were questions: a position always has a time (MP-2), an item needs a title (MP-3), a withdrawn value stays in the entity states (MP-4), an empty type is not
sent (MP-5), and texts are always texts (MP-6).

## Goals / Non-Goals

**Goals**: a Remote shows and controls a media player as with the released driver.

**Non-Goals**: groups of players (D-MP-1), a mute toggle (D-MP-2), the queue (D-MP-20, D-MB-14), images served by the driver (D-MP-16, D-MB-8), browsing of media sources
by their own request (D-MB-1, open).

## Decisions

### D1. A Remote is told changed features at once

As every changed definition (`entity-catalog`, ADR 0003 item 7), so nothing is needed for it here. For media players it happens often: in Home Assistant 2026.12 the features of Cast,
Spotify, Denon and MusicCast players depend on the app, the input, or whether something is playing. A Spotify player without playback can only select its source. A Remote
then shows no controls for volume and playback, and has them again with the next start. Decided by the maintainers on 2026-12-24 (MP-1). Today a Remote gets the features of the moment in which it asks for
the available entities, and one whose firmware does not know the message for a changed definition still does.

### D2. One handler for commands and media, for every player

A player is always added with its browser, also without the feature for browsing: the SDK keeps the handler of the first list, and the feature can come later. A Remote
that browses a player without the feature gets the error of Home Assistant, as today.

### D3. Attributes

The information on the media is replaced: what Home Assistant gives is set, the rest is cleared, with `clear_media` for the images and `replace_media` of the SDK (`8185038`), which leaves the time of a position without one to the SDK. The other attributes are left out when they are missing (ADR 0003 item 6). A position and
a duration are rounded to whole seconds.

The documentation of Home Assistant defines the title, the artist, the source, the sound mode and the like as text, and both lists as lists of texts. Home Assistant does not check what an integration sets,
so a number can come through. It is passed on as text, also as an entry of a list, and logged as a warning, since it is an error of the integration. The warning has the entity, the attribute and the kind
of the value, not the value, and comes once for each entity and attribute, not with every change. MP-6.

### D4. The clock

`Clock` has the last 32 delays, and for each player the time of Home Assistant with the converted one. It belongs to the connector, not to a connection, as today: after a
standby the states come before the first event. The arrival of an event is the moment the driver reads it. The entry of a player goes with the player.

### D5. The address of the server

Images and thumbnails that are a path get the address of Home Assistant. It is that of the series of the connection, since a setup can change it. It is kept beside the
numbers and ranges for the commands, where the browser reads it.

### D6. Browsing

The two requests and the conversion of an item are taken over with their tests. The list is read and cut in the task the SDK runs the browser in, so that a long list does not hold
up the events. The driver leaves out what a Remote cannot show before it counts and cuts the page.

A title, class, type or identifier that is a number is passed on as text, and logged as in D3, once for each player and member (MP-11). A Remote plays such an item with the identifier and the type as text,
which is what Home Assistant asks for. Any other kind of value makes the answer one that cannot be read, as before.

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
- [An item with an empty type] → The SDK leaves the type out. When a request to browse, to search or a `play_media` then has none, the driver sends an empty one, as today. Without it Home Assistant
  refuses the request. MP-5.
- [A text that is a list, an object or a truth value] → Cleared, or left out of a list, with the same warning.
- [Image addresses, identifiers and titles in a log] → Not logged: an image address has a token of Home Assistant.

## Migration Plan

Nothing is released with this change. Rollback is a revert.

Verification: the unit tests of the released driver for attributes, clock, requests, items and errors; tests with the simulated Remote and `fake-ha`, which has media
to browse; both drivers side by side with generated players, commands and lists, and on a real Home Assistant, reading only. Device checks (tasks, group 5)
need a Remote and a player.

### Results

With the implementation, on 2026-12-24, both drivers side by side on simulated Home Assistants whose clock is a minute behind:

- **Players.** 5,508 comparisons of generated definitions and attributes in two runs with regular values, after connecting and after four rounds of changes. Every definition was the same. Of the
  attributes, only what is listed below differed. Times of a position were compared with a tolerance of 0.7 seconds. 8,261 more, where most players had one attribute of a wrong type,
  differed only in how such a value is given (D3).
- **Commands.** 224 different combinations of command and parameters, each for three players. 179 gave the same answer and the same call. Of the others, 25 are commands without a service (501), 14 a `media_type`
  that is a number, one the former name of `action`, two a `repeat` that is none of the three modes, and three a number the SDK reads in another way.
- **Browsing and searching.** 4,000 requests with generated lists, pages and errors in two runs: Home Assistant got the same message every time, also for a missing, an empty and a `null` type or identifier
  (MP-5). The answers were the same but for `limit`, two items without a title (MP-3) and the name of the answer to a search. 7,390 more had one oddity each, in the request or the list.

- **A real Home Assistant (2026.12), reading only.** 40 players: the same identifiers, names, device classes, features, options and states, but for the three image sizes below. 37 of them were browsed, up to three levels
  deep, 183 answers in all: the same items, pages and error codes. The one difference is an empty `media_type`, which the SDK leaves out. When such an item is browsed, searched in or played, the driver sends the empty text (MP-5).

Found, and not in the plan (MP-7 to MP-10, MP-12):

- A position without a time had the time `null` with `clear_media` alone. Solved with `replace_media` of the SDK (MP-7).
- `media_position_updated_at` without a position is `null`. The released driver passes the timestamp on (MP-12).
- A search is answered with the message `media_search`, as the Integration API names it. The released driver answers it with `media_browse` (MP-8).
- A search with an empty list of media classes is sent without `media_filter_classes`. The released driver sends the empty list (MP-9).
- A parameter of the wrong type is refused with 400 by the SDK, as with every entity: a `media_type` of `play_media` that is a number. The released driver sends an empty type (MP-10).

Smaller differences, from the SDK or from what the specs say:

- The entity states have the attributes `media_image_url_small`, `_medium` and `_large` with `null`, since `clear_media` of the SDK clears them, too.
- A change that brings the feature for play actions or for searching has the list that belongs to it. With the released driver it comes with the entity states.
- A volume above 1 is 100. A mute or shuffle that is no truth value, another repeat mode, and a list that is none are left out. An attribute that is `null` in Home Assistant is left out as well.
- `seek` and `volume` take `90.0` as 90, and `seek` takes at most 4294967295.
- A request for page 2 without a `limit` gets the items 11 to 20, as `media-browsing` says. The released driver counts one item for each page before it and gives 2 to 11.
- A `page` or `limit` of 0 is refused with 400.
- A title is cut to 255 characters. A class or type above that, a thumbnail above 32,768 and a child with an identifier above 2,048 characters are left out.
- With firmware 2.15.0 or older, the count holds the children that the SDK leaves out because of their identifier (D-MB-11), and a browsed item with such an identifier itself is answered with 500.
  The SDK writes the first 40 characters of such an identifier to the log, which the driver cannot prevent.

## Open Questions

None.

Answered by the maintainers on 2026-12-24:

- **MP-1, features of a player that change with its state**: at once, as every other definition (D1). This answers EC-4.
- **MP-2, a position without a time**: the SDK adds the time it got the position. Today the time is `null`.
- **MP-3, a browsed item without a title**: it gets its identifier as title, or that of the entity at the top level. Today the title is empty, and the SDK refuses such an answer with 500. A child with an empty
  title is left out, like one without.
- **MP-4, a player that is off**: as EB-1, the entity states have the last volume, source and sound mode.
- **MP-5, an item with an empty type**: the SDK's way, as long as Home Assistant gets what it gets today. Checked in Home Assistant 2026.12.2: `media_player/browse_media` and `media_player/search_media`
  take identifier and type only together, the service `play_media` needs both, and all three accept an empty type. The SDK gives the driver an empty type and a missing one as such, and the driver
  sends an empty one for both. So the SDK needs no change. The tests of the released driver for this are taken over, and the whole way is tested: an item with an empty type is browsed, searched in and played.
- **MP-6, a text that is a number**: passed on as text, with a warning (D3). Today a Remote gets the number.
- **MP-7, how the SDK adds the time of MP-2** when the media information is cleared in the same update: with a method that replaces the media information, `replace_media`
  ([#239](https://github.com/unfoldedcircle/integration-rust-sdk/issues/239)).
- **MP-8, the name of the answer to a search**: `media_search`, as the Integration API names it.
- **MP-9, a search with an empty list of media classes**: it is not sent, since the SDK does not tell it from a missing one. For a player Home Assistant takes a missing list as an empty one. For a media source
  it passes on that there is none.
- **MP-10, a `media_type` of `play_media` that is no text**, such as a number: 400 from the SDK, as for every parameter of a wrong type. The released driver sends an empty type. A missing type and `null` are sent as an
  empty text, as today.
- **MP-11, a number instead of a text in an item of a browse or search answer**: as MP-6, passed on as text, with a warning (D6). Today the whole answer fails.
- **MP-12, `media_position_updated_at` without a position**, as an idle player can have it: `null`, like the position. The released driver passes the timestamp on, which has no use without a position.
