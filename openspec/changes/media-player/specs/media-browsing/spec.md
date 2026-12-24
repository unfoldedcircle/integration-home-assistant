# media-browsing Specification Delta

## ADDED Requirements

### Requirement: A browsed item without a title gets one

When Home Assistant gives no title for the browsed item itself, the media item SHALL have its `media_content_id` as title, and without that the entity
identifier of the media player.

#### Scenario: Item without a title

- **WHEN** Home Assistant answers a request for the media id `42` with an item whose title is null
- **THEN** the media item has the title `42`, and the children are given

### Requirement: An answer that cannot be read is an error of the server

When a successful answer of Home Assistant to a browse or search request has not the expected form, such as an item without an identifier, the Remote SHALL
get 500.

#### Scenario: Item without an identifier

- **WHEN** Home Assistant answers a browse request with a child that has no `media_content_id`
- **THEN** the Remote gets 500

### Requirement: A number instead of a text of an item is passed on as text

When Home Assistant gives a number as `title`, `media_class`, `media_content_type` or `media_content_id` of an item, the media item SHALL have it as text, and the other items SHALL be given. The driver SHALL log a warning
with the entity and the member, once for each of them while it runs, and SHALL NOT log the value.

#### Scenario: Album whose title is a number

- **WHEN** Home Assistant returns an album with the `title` 1984 and the `media_content_id` 42, both as numbers
- **THEN** the media item has the title "1984" and the media identifier "42", and the log has a warning for each of the two

## MODIFIED Requirements

### Requirement: Media class and type are taken over as Home Assistant names them

`media_class` and `media_type` SHALL be the names Home Assistant gives, also one that the
Integration API does not list. A class or type
that Home Assistant does not give, or gives as an empty text, SHALL be left out. A Remote then sends no type with its next request, and the driver sends an
empty one to Home Assistant.

#### Scenario: Type of an integration

- **WHEN** Home Assistant returns an item with the `media_content_type` `favorites`
- **THEN** the media item has the media type `favorites`

#### Scenario: Empty type

- **WHEN** Home Assistant returns an item with an empty `media_content_type`
- **THEN** the media item has no media type

### Requirement: Items without a title are left out

A child, and an item of a search, whose `title` Home Assistant gives as null or as an empty text SHALL be left out,
and the other items SHALL be given.

#### Scenario: One child without a title

- **WHEN** Home Assistant returns four children, one of them with a null title
- **THEN** the `items` of the answer hold the three others, and the answer counts three items

### Requirement: The driver makes the pages of an answer

Home Assistant returns all children of an item at once. The driver SHALL give the page that
`paging` of the request names: `limit` items, at most 100, after `limit` times the number of pages before
`page`. A request without `paging` SHALL get the first 10 items. The `pagination` of the answer
SHALL hold `count`, the number of items of all pages after the leaving out, `page`, the page
of the request, and `limit`, the number of items in the answer.

#### Scenario: First page without paging

- **WHEN** a Remote browses an item with 25 children without `paging`
- **THEN** the answer holds the first 10 children, the count 25 and the page 1

#### Scenario: Last page

- **WHEN** a Remote browses the same item with the page 3 and the limit 10
- **THEN** the answer holds the last 5 children, the count 25 and the page 3

#### Scenario: Page after the last one

- **WHEN** a Remote browses the same item with the page 4 and the limit 10
- **THEN** the answer holds the item without `items`, and the count 25

### Requirement: A request that gets no answer is answered with an error

When Home Assistant does not answer a browse or search request within 10 seconds, the driver
SHALL answer the Remote with 408 `REQUEST_TIMEOUT`.
When the connection to Home Assistant ends while the request waits, the driver SHALL answer with
500. A later answer of Home Assistant SHALL be ignored.

#### Scenario: Media source that hangs

- **WHEN** Home Assistant does not answer a browse request for 10 seconds
- **THEN** the Remote gets 408, and the connection to Home Assistant stays

#### Scenario: Connection lost while waiting

- **WHEN** the connection to Home Assistant ends 2 seconds after a browse request was sent
- **THEN** the Remote gets 500 for that request
