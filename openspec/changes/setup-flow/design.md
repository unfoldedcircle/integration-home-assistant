# Design

## Context

### Current State Analysis

Measured against `sdk-migration` at `bd99864`; line numbers are those of `crates/legacy/src/controller/handler/setup.rs` where no file is named.

- **The start** (`:53-90`): the connection to Home Assistant is closed. `expert` with the text `true` shows the expert page, anything else the address page. There is one page.
- **The input** (`:95-200`): one function for both pages. The address and the token are checked for their form only. A number below the lower limit of four fields is ignored, any other number is taken.
- **The address page** (`:203-335`): two forms, without fields when the Remote provides an address and a token.
- **The expert page** (`:340-560`): twelve fields with ranges, which only the user interface applies.
- **The end** (`:566-625`): the driver starts to connect, and reports `OK` after 2 seconds, whatever became of the connection.
- **Texts** in the code: English, most in German, some in French. The introduction page is in `driver.json`, in the same three languages.
- **The new driver**: `SettingsStore` stores and loads (M4). `HomeAssistant::start` (`crates/intg-hass/src/home_assistant.rs`) takes the settings once.

### What the SDK provides

`SetupFlow` and `SetupContext`: `ask`, `ask_again` with an error, the values of the introduction page, the abort. One setup at a time; it ends when its Remote disconnects, and a new one of the same Remote replaces it. `Catalog` for texts.
A Remote with an older Integration API gets the error as a text on the page.

## Goals / Non-Goals

**Goals**: a user can set up the driver and change its settings, and learns at once what is wrong.

**Non-Goals**: completing an address without port or path (D-DS-13), searching for a server, more than one server, the log level as a setting.

## Decisions

### D1. The connection is checked after the last page

The pages are: the address page, then the expert page if `expert` is ticked, then the check. When it fails, the address page comes again with the reason, and after it the expert page if it was part of the setup. Both have what the user entered.

The migration plan had the check on the address page, before the expert page. That does not work for a server with a certificate the system does not trust, which today is reached with the expert setting
`disable_cert_validation`: the check would fail before the user gets to it. SF-2.

**Saving without a connection.** A setup has to be possible while Home Assistant cannot be reached, or a user could not correct settings that do not work. The address page that is shown after a failed check has one more field, the checkbox
`save_anyway`, not ticked. When the user ticks it, the driver stores what was entered, on the expert page too, without another check and without the expert page again, and ends the setup with `OK`. It then tries to connect as after every start.
The checkbox comes with every kind of failure, also with a rejected token, so that nobody is stuck. An address that is no address and a missing token are errors all the same. SF-1.

### D2. The check is a connection of its own

`ha_client::connect` with the entered settings, until the login is accepted or rejected or the connection ends, at most 15 seconds in all. It is closed before the setup goes on. It does nothing after the login (`Config::login_only`): the Unfolded Circle component would
take a second connection with the name of the Remote for the one of the Remote. The supervisor and the connection in use are not touched by it.
Every check makes one login. A wrong token is one failed login at Home Assistant for each time the user continues.

- Alternative: give the new settings to the supervisor and wait. Rejected: a wrong address would end a working connection, and make the entities unavailable.

What the user gets to read:

| What happened | Text |
|---|---|
| The token was rejected | Home Assistant does not accept the access token |
| No answer in time | No answer, check the address and that Home Assistant is running |
| The name is not known, or the connection is refused | Cannot be reached, with the address |
| TLS | The certificate is not trusted, or the server has no TLS; names the expert setting |
| An HTTP status, or no WebSocket server | The server answers, but it is not the WebSocket API of Home Assistant, with an example address |
| Anything else | The connection failed, the log has the reason |

### D3. New settings take effect without a restart

After a check that succeeded the settings are stored, then given to the connector, which holds them in a `watch`. A connection in use ends itself when they change, and the next attempt starts a new series (ADR 0006 item 3) at once, through
`SupervisorHandle::retry`. Before that `SupervisorHandle::set_policy` gets the new reconnect delays (SDK `dc29673`, SF-9). The setup waits until that connection is usable, at most 10 seconds, and then ends with `OK`, also if it is not yet: the check has shown that the settings work.

### D4. An empty token field keeps the token

As today the field is always empty. When the page is shown again after an error, the token the user has entered before is kept in the flow, and the label says that an empty field keeps it.
A token that Home Assistant has rejected is not kept: the empty field stands for the token from before the setup again. Otherwise a user who gives up on the new token would send the rejected one again, or store it with `save_anyway`. SF-10.

### D5. Limits

One table with the limits of the fields, for the page, the input and the stored file. Two rules concern two fields: the heartbeat timeout is longer than the interval, and the longest reconnect delay is not shorter than the first.
They hold for an answer that has one of the two fields. The released driver stores any two delays, and a user with such a file has to get past the address page.

- **A stored value above its limit is capped** when it is read, with a warning in the log. The file is not changed by that. The checks of today for too small values follow, unchanged. SF-5.
- **The heartbeat interval 0 means off**, for ping messages and ping frames. The timeout has no meaning then and is not compared. 0 is what the label says today, what the client of ADR 0005 takes as off, and needs no thirteenth field. The page
  declares 0 to 60, since a number field has one range, and 1 to 4 is an error of the input. The timeout begins at 6 and its label no longer says that 0 disables it. The driver logs a warning at each connection without a heartbeat. SF-4.

### D6. Texts

`crates/intg-hass/locales/<language>.json`, in ICU MessageFormat, listed by the build script, as the Android TV driver has them: `da_DK`, `de_CH`, `de_DE`, `en_US`, `es_ES`, `fi_FI`, `fr_FR`, `hu_HU`, `it_IT`, `nl_NL`, `no_NO`, `pl_PL`,
`pt_PT`, `sk_SK`, `sv_SE`. The texts of today in English, German and French are taken over. The introduction page stays in `driver.json`, which gets the other languages as well. A test checks that every document
has every key with the same parameters.

A setup page and its errors are sent in the language of the setup, which the SDK knows (`SetupContext::language`), and in English, and in all languages when the Remote has named none. A language the driver does not have gets its other variant, such as `de_DE`
for `de_AT`, or English. The Integration API asks for this from version 0.19.0 on. The SDK does it since `83204ad` ([#241](https://github.com/unfoldedcircle/integration-rust-sdk/issues/241)), and always adds English. The introduction page is part of the metadata, which a Remote reads before
a setup, and keeps all languages. SF-8.

### Bounds

| What | Bound | When it is exceeded |
|---|---|---|
| A setup | 300 seconds, or `UC_SETUP_TIMEOUT` (SF-6) | The Remote gets `TIMEOUT`, nothing is stored |
| A check | 15 seconds | "No answer" |
| The wait for the connection at the end | 10 seconds | The setup ends with `OK` |
| Setups at the same time | One | A second Remote gets an error (SF-7) |

## Failure Mode Analysis

- [Home Assistant is not running during a reconfiguration] → The check fails, at the latest after 15 seconds, and the user can save without a connection (D1).
- [Settings that do not work are saved without a connection] → The driver is configured and not connected. Another setup corrects them. A rejected token is not tried again before that.
- [The heartbeat is off and Home Assistant disappears without closing the connection] → The driver notices it only when it sends something and the system gives up. That is what the setting asks for; the warning in the log names it.
- [A stored frame size above 16384 is capped, and Home Assistant sends a larger message] → The connection ends when that message comes, each time. The warning of the capping and the error name the limit.
- [The Remote is gone or the user aborts during a check] → The connection of the check is dropped, nothing is stored.
- [An abort, a lost Remote or the time limit while the driver waits for the new connection] → The settings are stored and in use by then, and stay. The time limit is reported as an error all the same.
- [The settings cannot be stored] → The address page is shown again with that reason; the settings in effect stay (D-DS-4).
- [The driver ends between storing and connecting] → The new settings are used at the next start.
- [`UC_HASS_URL` or `UC_HASS_TOKEN` is set] → The entered settings are used until the driver restarts, as today (D-DC-6).
- [The Remote provides address and token, and the check fails] → The page without fields is shown again with the reason. The files are read again for the next check.
- [The user enters another address and no token] → The stored token is sent to that address, as today.
- [The address has a user name and password, or the token is in an error text] → No text and no log has the token; an address is shown and logged without them.
- [A setup while another Remote uses the driver] → Its entities are unavailable for a moment when the settings change.

## Migration Plan

Nothing is released by itself. The first pre-release can be built after this change. Rollback is a revert: the released driver reads the stored file (`driver-configuration`).

Verification: unit tests for the input of the pages; tests with the simulated Remote and `fake-ha` for the pages, the check, the change of the settings and the abort, also with TLS; the unit tests of the released driver for the address. The
pages side by side with those of the released driver in English, German and French.

## Results

Checked on 2026-12-24:

- **The pages of both drivers** side by side in English, German and French: a first setup, a reconfiguration, and connection data of the Remote, each with and without `expert`. The fields, their order, types, values, ranges and texts are the
  same, except: the settings `disconnect_in_standby` and `reconnect.attempts` are gone; `heartbeat_timeout` begins at 6 and its label does not name 0 any more; the name of the component is corrected; the German and French texts that were missing
  are there; and a link in the French text that was not shown as one is corrected. The field `save_anyway` comes only after a failed check.
- **An entered address** is read by the rule of the released driver, with its unit tests.
- **A stored value below the range** of its field is shown as the lowest value, since the page could not be sent with it: the timeout 0 of a heartbeat that is off.
- **An independent review** found that stored reconnect delays that do not fit prevented every setup, and that a rejected token could replace the working one. Both are corrected, with tests.
- **The log** of a setup with a rejected and an accepted token, at the level `trace` and with all message tracing, has neither of them.
- **A real server**, Home Assistant with 555 offered entities: a rejected token, an address without the path of the API, an unknown host, and then the right address with the token of an earlier page. Each answer came after 0.1 seconds, with its reason
  or the end of the setup, and the entities were there.
- **Reviewed by nobody yet**: the texts in the 11 new languages, which a model has translated.

## Open Questions

None that needs a decision. The SDK has what SF-6 and SF-8 need since `83204ad`.

Answered by the maintainers on 2026-12-24:

- **SF-1, Home Assistant cannot be reached during a setup**: a setup has to work without a connection, so that a user can correct settings that do not work (D1).
- **SF-2, the check comes after the expert page**: yes (D1).
- **SF-3, the connection during a setup**: it stays until new settings are stored. Today it is closed at the start of a setup.
- **SF-4, a heartbeat of 0**: it has to be possible to turn the heartbeat off, as an expert setting that is on by default. With the interval 0, not with another checkbox (D5).
- **SF-5, a stored value above the limits of the page**: it is capped (D5).
- **SF-6, the time limit**: 300 seconds as today, and none with `UC_SETUP_TIMEOUT` 0, which the SDK has. An invalid value is logged as an error and the default is used. The SDK does it since `a98c31e` ([#240](https://github.com/unfoldedcircle/integration-rust-sdk/issues/240)).
- **SF-7, a second Remote starts a setup while one runs**: 503 instead of 400, and the same Remote starts over.
- **SF-8, the texts**: the 15 languages, the new ones translated by a model and to be reviewed. "Home Assistance UC component" is corrected to "Unfolded Circle for Home Assistant component". Only the language of the Remote is sent, or all if
  it is not known (D6). The SDK sends English as well, which is fine.
- **SF-9, new reconnect delays**: the SDK has it since `dc29673` ([#233](https://github.com/unfoldedcircle/integration-rust-sdk/issues/233), D3).
- **SF-10, a token that Home Assistant has rejected**: it is not kept. An empty field means the token from before the setup (D4).
