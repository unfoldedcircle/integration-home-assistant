# media-browsing Specification

## Purpose

A Remote can browse and search the media of a media player and play what it found. The driver has
no media of its own: it passes each request on to Home Assistant and turns the answer into media
items of the Integration API. This capability defines what the driver asks Home Assistant, how an item of Home Assistant becomes an item for the Remote, what is
left out, how the pages of an answer are made, and what a request is answered when it fails. The
media player itself, its features `browse_media` and `search_media`, the media classes of a
search and its command `play_media` are defined by `media-player-entity`, the matching of
answers by `home-assistant-connection`.

## Requirements

### Requirement: Media is browsed through the media player of Home Assistant

For a request `browse_media` of a Remote, the driver SHALL send Home Assistant
`media_player/browse_media` with `entity_id`, the entity identifier of the request. It SHALL do
so also for an item of a media source of Home Assistant, whose identifier starts with
`media-source://`: the media player leaves out what it cannot play.

#### Scenario: Folder of own media files

- **WHEN** a Remote browses `media_player.living_room` with the media id `media-source://media_source/local/Music`
- **THEN** the driver sends `media_player/browse_media` for `media_player.living_room`, not a request to the media source

### Requirement: The top level is browsed without a media id and type, an item with both

A request without `media_id` and without `media_type` SHALL be sent without `media_content_id`
and `media_content_type`: Home Assistant answers with the top level of the player. A request
with one of them or both SHALL be sent with both, `media_id` as `media_content_id` and
`media_type` as `media_content_type`, unchanged, and a missing one as an empty text. An empty
text of the request SHALL be sent as an empty text.

#### Scenario: Top level

- **WHEN** a Remote browses `media_player.living_room` without a media id and type
- **THEN** the request to Home Assistant holds the `entity_id` and neither `media_content_id` nor `media_content_type`

#### Scenario: Item with an id and a type

- **WHEN** a Remote browses with the media id `42` and the media type `album`
- **THEN** the request holds `media_content_id` `42` and `media_content_type` `album`

#### Scenario: Item with an empty id

- **WHEN** a Remote browses with an empty media id and the media type `favorites`
- **THEN** the request holds `media_content_id` as an empty text and `media_content_type` `favorites`

#### Scenario: Item without a type

- **WHEN** a Remote browses with the media id `speaker://media/1028/service?name=Favorites` and no media type
- **THEN** the request holds that `media_content_id` and `media_content_type` as an empty text

### Requirement: An item of Home Assistant becomes a media item

A media item SHALL have `media_id`, the `media_content_id` of Home Assistant unchanged, also when
it is empty; `title`; `media_class`; `media_type`, the `media_content_type`; `thumbnail`; and
`can_play`, `can_browse` (the `can_expand` of Home Assistant) and `can_search`, each only when it
is true. It SHALL have no subtitle, artist, album and duration.

#### Scenario: Album

- **WHEN** Home Assistant returns an item with the title "Blue Hour", `media_class` `album`, `media_content_type` `album`, `media_content_id` `42`, `can_play` true and `can_expand` true
- **THEN** the media item has the title "Blue Hour", the class `album`, the type `album`, the id `42`, `can_play` and `can_browse` true, and no `can_search`

### Requirement: Media class and type are taken over as Home Assistant names them

`media_class` and `media_type` SHALL be the names Home Assistant gives, also one that the
Integration API does not list. A `media_content_type` that is an empty text SHALL stay an empty
text and SHALL NOT be left out: a Remote sends it back with the next request. A class or type
that Home Assistant does not give SHALL be left out.

#### Scenario: Type of an integration

- **WHEN** Home Assistant returns an item with the `media_content_type` `favorites`
- **THEN** the media item has the media type `favorites`

#### Scenario: Empty type

- **WHEN** Home Assistant returns an item with an empty `media_content_type`
- **THEN** the media item has the media type as an empty text

### Requirement: Flags of an item are read leniently

`can_play`, `can_expand` and `can_search` of an item of Home Assistant SHALL count as true for
the boolean true, the number 1, and the texts `1` and `true` in any case of the letters. A flag
that is missing, another number or another text SHALL count as false, and SHALL NOT make the
answer fail.

#### Scenario: Flags that are no booleans

- **WHEN** Home Assistant returns an item with `can_play` as an empty text, `can_expand` 0 and `can_search` the text `False`
- **THEN** the media item has none of the three flags, and the answer is given

### Requirement: The thumbnail of an item is an address a Remote can load

A thumbnail that starts with `http` SHALL be passed on unchanged. One that starts with `/` SHALL
be completed with the address of the Home Assistant server: the scheme `https` when the driver
connects with `wss` and `http` otherwise, the host and the port. An empty thumbnail SHALL be left
out. This holds for the browsed item, its children and the items of a search.

#### Scenario: Path of the image proxy

- **GIVEN** the driver is connected to `ws://homeassistant.local:8123/api/websocket`
- **WHEN** Home Assistant returns an item with the thumbnail `/api/media_player_proxy/media_player.living_room?token=abc`
- **THEN** the thumbnail of the media item is `http://homeassistant.local:8123/api/media_player_proxy/media_player.living_room?token=abc`

#### Scenario: Empty thumbnail

- **WHEN** Home Assistant returns an item with an empty text as thumbnail
- **THEN** the media item has no thumbnail

### Requirement: The answer holds the browsed item with one level of children

The answer to `browse_media` SHALL hold `media`, the media item of the item Home Assistant
returns, and in its `items` the media items of the children of that item. Children of a child
SHALL NOT be given. An item without children, and one whose children are all left out, SHALL
have no `items`.

#### Scenario: Album with tracks

- **WHEN** Home Assistant returns the album "Blue Hour" with three tracks as children
- **THEN** `media` is the album, and its `items` are the three tracks without `items` of their own

#### Scenario: Track

- **WHEN** Home Assistant returns an item without children
- **THEN** `media` is that item without `items`

### Requirement: Sources that hold no music are left out

A child, and an item of a search, SHALL be left out when its `media_content_id` is exactly one of
`media-source://camera`, `media-source://image`, `media-source://image_upload`,
`media-source://synology_dsm`, `media-source://tts`, `media-source://ai_task` and
`media-source://shelly`.

#### Scenario: Media sources of Home Assistant

- **WHEN** Home Assistant returns the children `media-source://radio_browser`, `media-source://camera` and `media-source://tts`
- **THEN** the `items` of the answer hold only `media-source://radio_browser`

### Requirement: Items without a title are left out

A child, and an item of a search, whose `title` Home Assistant gives as null SHALL be left out,
and the other items SHALL be given.

#### Scenario: One child without a title

- **WHEN** Home Assistant returns four children, one of them with a null title
- **THEN** the `items` of the answer hold the three others, and the answer counts three items

### Requirement: The driver makes the pages of an answer

Home Assistant returns all children of an item at once. The driver SHALL give the page that
`paging` of the request names: `limit` items, after `limit` times the number of pages before
`page`. A request without `paging` SHALL get the first 10 items. The `pagination` of the answer
SHALL hold `count`, the number of items of all pages after the leaving out, and `page`, the page
of the request.

#### Scenario: First page without paging

- **WHEN** a Remote browses an item with 25 children without `paging`
- **THEN** the answer holds the first 10 children, the count 25 and the page 1

#### Scenario: Last page

- **WHEN** a Remote browses the same item with the page 3 and the limit 10
- **THEN** the answer holds the last 5 children, the count 25 and the page 3

#### Scenario: Page after the last one

- **WHEN** a Remote browses the same item with the page 4 and the limit 10
- **THEN** the answer holds the item without `items`, and the count 25

### Requirement: A search is sent to the media player of Home Assistant

For a request `search_media` of a Remote, the driver SHALL send `media_player/search_media` with
`entity_id`, `search_query`, the `query` of the request, the media id and type as for browsing
(none of them, or both), and `media_filter_classes`, the `filter.media_classes` of the request,
when the request has them.

#### Scenario: Search in the whole library

- **WHEN** a Remote searches `media_player.living_room` for "blue" without a media id and type
- **THEN** the driver sends `media_player/search_media` with the `entity_id` and `search_query` "blue", without `media_content_id`, `media_content_type` and `media_filter_classes`

#### Scenario: Search in an item

- **WHEN** a Remote searches for "blue" with the media id `42` and no media type
- **THEN** the request holds `media_content_id` `42` and `media_content_type` as an empty text

### Requirement: A media source of Home Assistant is searched with its own request

When the media id of a search starts with `media-source://`, the driver SHALL send
`media_source/search_media` instead, with `media_content_id`, `search_query` and
`media_filter_classes` when given, and without `entity_id` and `media_content_type`.

#### Scenario: Search in the radio stations

- **WHEN** a Remote searches for "jazz" with the media id `media-source://radio_browser`, the media type `app` and the media class `music`
- **THEN** the driver sends `media_source/search_media` with `media_content_id` `media-source://radio_browser`, `search_query` "jazz" and `media_filter_classes` with `music`, and nothing else but the message identifier

### Requirement: The answer to a search is a list of media items

The answer to `search_media` SHALL hold `media`, the media items of the list Home Assistant
returns, without `items`, with the same leaving out and the same pages as for browsing, and
`pagination` with `count` and `page`. A result of Home Assistant without a list SHALL give an
empty `media`.

#### Scenario: Three results

- **WHEN** Home Assistant returns three items for a search, none of them left out
- **THEN** `media` holds the three media items, and the count is 3

#### Scenario: Nothing found

- **WHEN** Home Assistant returns a result without a list
- **THEN** `media` is empty and the count is 0

### Requirement: An error of Home Assistant is answered with a matching result code

When Home Assistant answers a browse or search request with an error, the driver SHALL answer
the Remote with 404 `NOT_FOUND` for the code `entity_not_found`, 400 `BAD_REQUEST` for
`invalid_format` and `service_validation_error`, and 503 `SERVICE_UNAVAILABLE` for
`not_supported`, each with the message of Home Assistant. Another error SHALL be answered with
500, except for the two of the next requirement.

#### Scenario: Unknown media player

- **WHEN** Home Assistant answers a browse request with the error `entity_not_found`
- **THEN** the Remote gets 404 `NOT_FOUND` with the message of Home Assistant

#### Scenario: Player that cannot browse

- **WHEN** Home Assistant answers with the error `not_supported`
- **THEN** the Remote gets 503 `SERVICE_UNAVAILABLE`

#### Scenario: Another error

- **WHEN** Home Assistant answers with the error `timeout`
- **THEN** the Remote gets 500

### Requirement: Two errors are told by their message

An error `unknown_error` whose message holds "media not found" or "invalid path", in any case of
the letters, SHALL be answered with 404 `NOT_FOUND`. An error `home_assistant_error` whose
message holds "media content type must be one of" SHALL be answered with 400 `BAD_REQUEST`. Both
SHALL carry the message of Home Assistant.

#### Scenario: Item that is gone

- **WHEN** Home Assistant answers with `unknown_error` and the message "Media not found: playlist 12"
- **THEN** the Remote gets 404 `NOT_FOUND` with that message

### Requirement: A request that gets no answer is answered with an error

When Home Assistant does not answer a browse or search request within 10 seconds, the driver
SHALL answer the Remote with 503 `SERVICE_UNAVAILABLE` and a message that names the timeout.
When the connection to Home Assistant ends while the request waits, the driver SHALL answer with
500. A later answer of Home Assistant SHALL be ignored.

#### Scenario: Media source that hangs

- **WHEN** Home Assistant does not answer a browse request for 10 seconds
- **THEN** the Remote gets 503 `SERVICE_UNAVAILABLE`, and the connection to Home Assistant stays

#### Scenario: Connection lost while waiting

- **WHEN** the connection to Home Assistant ends 2 seconds after a browse request was sent
- **THEN** the Remote gets 500 for that request

### Requirement: Without a connection to Home Assistant nothing is browsed or searched

While the driver is not connected to Home Assistant, also while it connects, it SHALL answer
`browse_media` and `search_media` with 503 `SERVICE_UNAVAILABLE` and the message that Home
Assistant is not connected. While it is connected, a request without `entity_id`, and a search
without `query`, SHALL be answered with 400 `BAD_REQUEST`, and nothing SHALL be sent to Home
Assistant.

#### Scenario: Home Assistant cannot be reached

- **GIVEN** a configured driver whose Home Assistant server cannot be reached
- **WHEN** a Remote browses `media_player.living_room`
- **THEN** the Remote gets 503 `SERVICE_UNAVAILABLE`

#### Scenario: Search without a query

- **GIVEN** the driver is connected to Home Assistant
- **WHEN** a Remote sends `search_media` with an `entity_id` and no `query`
- **THEN** the Remote gets 400 `BAD_REQUEST`

### Requirement: An item is played and browsed further with the id and type it was given

The driver SHALL keep nothing of an answer. The `media_id` and the `media_type` of a media item
are those of Home Assistant, so a Remote that gives them to a later `browse_media`,
`search_media` or to the command `play_media` of `media-player-entity` names the same item to
Home Assistant.

#### Scenario: Radio station

- **GIVEN** a browse answer held the item `media-source://radio_browser/9608` with the media type `audio/mpeg`
- **WHEN** a Remote sends `play_media` for the media player with that media id and type
- **THEN** Home Assistant is asked to play `media-source://radio_browser/9608` with the content type `audio/mpeg`
