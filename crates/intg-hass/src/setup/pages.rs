// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The pages of the setup, and what the user has entered.

use std::ops::RangeInclusive;

use ucr_integration::Text;
use ucr_integration::i18n::Args;
use ucr_integration::setup::{Field, Form, InputValues};
use url::Url;

use crate::settings::{Access, AddressError, ConnectionSettings, Settings, limits, parse_address};
use crate::texts::Section;

/// The field that only the page after a failed check has.
const SAVE_ANYWAY: &str = "save_anyway";

/// The settings of a setup that is not finished, and what is wrong with the last answer.
pub(super) struct Draft {
    pub(super) settings: Settings,
    /// The last answer, if it could not be used: the page shows it again.
    refused: Option<InputValues>,
}

impl Draft {
    pub(super) fn new(settings: Settings) -> Self {
        Self {
            settings,
            refused: None,
        }
    }

    /// Takes every field the answer has, whatever page it is for. `access` is what the draft connects
    /// with so far.
    ///
    /// # Errors
    ///
    /// What is wrong with it. Then only an entered token is kept: the field is empty when the page is
    /// shown again.
    pub(super) fn take(
        &mut self,
        input: &InputValues,
        access: &Access,
        texts: &Section,
    ) -> Result<(), Text> {
        if let Some(token) = input.get("token").map(str::trim)
            && !token.is_empty()
        {
            token.clone_into(&mut self.settings.token);
        }
        let taken = self.taken(input, access, texts);
        self.refused = taken.is_err().then(|| input.clone());
        self.settings = taken?;
        Ok(())
    }

    fn taken(
        &self,
        input: &InputValues,
        access: &Access,
        texts: &Section,
    ) -> Result<Settings, Text> {
        let mut settings = self.settings.clone();
        if let Some(entered) = input.get("url") {
            let url = address(entered).map_err(|key| texts.get(key))?;
            // One that the Remote provides is shown, but not a setting of the driver.
            if url != access.url {
                settings.url = url;
            }
        }
        let connection = &mut settings.connection;
        for number in numbers() {
            if let Some(entered) = input.get(number.id) {
                let value = number.read(entered);
                let value = value.ok_or_else(|| number.problem(texts))?;
                (number.set)(connection, value);
            }
        }
        for switch in SWITCHES {
            if input.get(switch.id).is_some() {
                *(switch.of)(connection) = input.checked(switch.id);
            }
        }
        // Only for a page that has the fields. The released driver stores any two values: the user could
        // not even change the address with them.
        let has = |id| input.get(id).is_some();
        let reconnect = &connection.reconnect;
        let entered = has("reconnect.duration_ms") || has("reconnect.duration_max_ms");
        if entered && reconnect.duration_max_ms < reconnect.duration_ms {
            return Err(texts.get("error.reconnect_order"));
        }
        let heartbeat = &connection.heartbeat;
        let entered = has("heartbeat_interval") || has("heartbeat_timeout");
        if entered && heartbeat.interval_sec != 0 && heartbeat.timeout_sec <= heartbeat.interval_sec
        {
            return Err(texts.get("error.heartbeat_order"));
        }
        Ok(settings)
    }

    /// Home Assistant has rejected the entered token: an empty field stands for this one again, which was
    /// in effect before.
    pub(super) fn restore_token(&mut self, before: &str) {
        before.clone_into(&mut self.settings.token);
    }

    /// The text of a field: as the user has entered it, if that could not be used.
    fn entered(&self, id: &str) -> Option<&str> {
        self.refused.as_ref().and_then(|refused| refused.get(id))
    }

    /// The page for the address and the token. Without a field if the Remote provides them.
    ///
    /// `failed`: the check of the connection has failed before.
    pub(super) fn address_page(
        &self,
        texts: &Section,
        access: &Access,
        provided: bool,
        failed: bool,
    ) -> Form {
        let form = Form::new(texts.get("title")).id("address");
        let form = if provided {
            let info = texts.get("info.provided");
            let label = texts.get("url.provided");
            form.field(Field::label("info", texts.get("info.label"), info))
                .field(Field::label("url", label, shown(&access.url)))
        } else {
            let token = if access.token.is_empty() {
                "token.first"
            } else {
                "token.keep"
            };
            let url = self.entered("url");
            let url = url.map_or_else(|| access.url.to_string(), str::to_owned);
            let note = texts.get("info.note");
            form.field(Field::label("info", texts.get("info.label"), note))
                .field(Field::text("url", texts.get("url.label")).value(url))
                .field(Field::password("token", texts.get(token)))
        };
        if failed {
            let ticked = self.entered(SAVE_ANYWAY) == Some("true");
            form.field(Field::checkbox(
                SAVE_ANYWAY,
                texts.get("save_anyway"),
                ticked,
            ))
        } else {
            form
        }
    }

    /// The page for the settings of the connection.
    pub(super) fn expert_page(&self, texts: &Section) -> Form {
        let form = Form::new(texts.get("expert.title")).id("expert");
        let form = numbers().into_iter().fold(form, |form, number| {
            let entered = self.entered(number.id);
            let entered = entered.and_then(|entered| entered.trim().parse().ok());
            let value = entered.unwrap_or_else(|| {
                let value = (number.get)(&self.settings.connection);
                if number.or_zero && value == 0.0 {
                    value
                } else {
                    // A stored value can be too low, such as the timeout of a heartbeat that is off.
                    // The page could not be sent with it.
                    value.max(number.min)
                }
            });
            let mut field = Field::number(number.id, texts.get(number.label), value)
                .min(if number.or_zero { 0.0 } else { number.min })
                .max(number.max);
            if number.decimals > 0 {
                field = field.decimals(number.decimals);
            }
            if let Some(unit) = number.unit {
                field = field.unit(texts.get(unit));
            }
            form.field(field)
        });
        let mut connection = self.settings.connection.clone();
        SWITCHES.into_iter().fold(form, |form, switch| {
            let checked = self.entered(switch.id).map(|entered| entered == "true");
            let checked = checked.unwrap_or(*(switch.of)(&mut connection));
            form.field(Field::checkbox(switch.id, texts.get(switch.label), checked))
        })
    }
}

/// Whether the user wants to save the settings although the check has failed.
pub(super) fn saves_anyway(input: &InputValues) -> bool {
    input.checked(SAVE_ANYWAY)
}

/// An address as a page may show it: without a user, a query and a fragment, which can hold a secret.
pub(super) fn shown(url: &Url) -> String {
    let mut url = url.clone();
    url.set_query(None);
    url.set_fragment(None);
    // Fails only for an address without a host, which has no user either.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.to_string()
}

/// Reads an address as a user enters it, which can be without the scheme.
///
/// # Errors
///
/// The key of the text that says what is wrong
fn address(entered: &str) -> Result<Url, &'static str> {
    let entered = entered.trim();
    if entered.is_empty() {
        return Err("error.address_missing");
    }
    let with_scheme = || Url::parse(&format!("ws://{entered}"));
    let url = match Url::parse(entered) {
        // The parser takes the host of `host:port` for a scheme.
        Ok(url) if !url.has_host() => with_scheme(),
        Err(url::ParseError::RelativeUrlWithoutBase) => with_scheme(),
        parsed => parsed,
    };
    let url = url.map_err(|_| "error.address_invalid")?;
    parse_address(url.as_str()).map_err(|error| match error {
        AddressError::Scheme(_) => "error.address_scheme",
        AddressError::NoUrl(_) => "error.address_invalid",
    })
}

/// A number of the expert page.
struct Number {
    id: &'static str,
    label: &'static str,
    unit: Option<&'static str>,
    min: f64,
    max: f64,
    /// 0 as well, although it is below the smallest value.
    or_zero: bool,
    decimals: u8,
    get: fn(&ConnectionSettings) -> f64,
    set: fn(&mut ConnectionSettings, f64),
}

impl Number {
    /// The entered value, if it can be used. A Remote can send a whole number as `10.0`.
    fn read(&self, entered: &str) -> Option<f64> {
        let value: f64 = entered.trim().parse().ok()?;
        let in_range = (self.min..=self.max).contains(&value) || (self.or_zero && value == 0.0);
        (in_range && (self.decimals > 0 || value.fract() == 0.0)).then_some(value)
    }

    fn problem(&self, texts: &Section) -> Text {
        let args = Args::new()
            .with("min", self.min.to_string())
            .with("max", self.max.to_string());
        let key = if self.or_zero {
            "error.number_or_zero"
        } else {
            "error.number"
        };
        texts.about(self.label, &texts.with(key, &args))
    }
}

/// The numbers in the order of the page. The values that are set are whole and in their range.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn numbers() -> [Number; 8] {
    let whole = |id, label, unit, (min, max): (u64, u64)| Number {
        id,
        label,
        unit: Some(unit),
        min: min as f64,
        max: max as f64,
        or_zero: false,
        decimals: 0,
        get: |_| 0.0,
        set: |_, _| {},
    };
    let seconds = |range: RangeInclusive<u8>| (u64::from(*range.start()), u64::from(*range.end()));
    let factor = limits::RECONNECT_FACTOR;
    [
        Number {
            get: |c| c.connection_timeout.into(),
            set: |c, value| c.connection_timeout = value as u8,
            ..whole(
                "connection_timeout",
                "expert.connection_timeout",
                "unit.seconds",
                seconds(limits::CONNECTION_TIMEOUT),
            )
        },
        Number {
            get: |c| c.request_timeout.into(),
            set: |c, value| c.request_timeout = value as u8,
            ..whole(
                "request_timeout",
                "expert.request_timeout",
                "unit.seconds",
                seconds(limits::REQUEST_TIMEOUT),
            )
        },
        Number {
            get: |c| c.max_frame_size_kb as f64,
            set: |c, value| c.max_frame_size_kb = value as u64,
            ..whole(
                "max_frame_size_kb",
                "expert.max_frame_size",
                "unit.kilobytes",
                limits::MAX_FRAME_SIZE_KB.into_inner(),
            )
        },
        Number {
            get: |c| c.reconnect.duration_ms as f64,
            set: |c, value| c.reconnect.duration_ms = value as u64,
            ..whole(
                "reconnect.duration_ms",
                "expert.reconnect_first",
                "unit.milliseconds",
                limits::RECONNECT_FIRST_MS.into_inner(),
            )
        },
        Number {
            get: |c| c.reconnect.duration_max_ms as f64,
            set: |c, value| c.reconnect.duration_max_ms = value as u64,
            ..whole(
                "reconnect.duration_max_ms",
                "expert.reconnect_longest",
                "unit.milliseconds",
                limits::RECONNECT_LONGEST_MS.into_inner(),
            )
        },
        Number {
            id: "reconnect.backoff_factor",
            label: "expert.reconnect_factor",
            unit: None,
            min: (*factor.start()).into(),
            max: (*factor.end()).into(),
            or_zero: false,
            decimals: 1,
            get: |c| c.reconnect.backoff_factor.into(),
            set: |c, value| c.reconnect.backoff_factor = value as f32,
        },
        Number {
            or_zero: true,
            get: |c| c.heartbeat.interval_sec as f64,
            set: |c, value| c.heartbeat.interval_sec = value as u64,
            ..whole(
                "heartbeat_interval",
                "expert.heartbeat_interval",
                "unit.seconds",
                limits::HEARTBEAT_INTERVAL.into_inner(),
            )
        },
        Number {
            get: |c| c.heartbeat.timeout_sec as f64,
            set: |c, value| c.heartbeat.timeout_sec = value as u64,
            ..whole(
                "heartbeat_timeout",
                "expert.heartbeat_timeout",
                "unit.seconds",
                limits::HEARTBEAT_TIMEOUT.into_inner(),
            )
        },
    ]
}

/// A checkbox of the expert page.
struct Switch {
    id: &'static str,
    label: &'static str,
    of: fn(&mut ConnectionSettings) -> &mut bool,
}

const SWITCHES: [Switch; 2] = [
    Switch {
        id: "ping_frames",
        label: "expert.ping_frames",
        of: |c| &mut c.heartbeat.ping_frames,
    },
    Switch {
        id: "disable_cert_validation",
        label: "expert.disable_cert_validation",
        of: |c| &mut c.disable_cert_validation,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Heartbeat, Reconnect};

    const TOKEN: &str = "a-secret-token";

    fn texts() -> Section {
        crate::texts::Texts::new().expect("valid documents").setup()
    }

    fn settings() -> Settings {
        Settings {
            url: parse_address("ws://ha.example.com:8123/api/websocket").expect("an address"),
            token: TOKEN.to_owned(),
            connection: ConnectionSettings::default(),
        }
    }

    fn access(settings: &Settings) -> Access {
        Access {
            url: settings.url.clone(),
            token: settings.token.clone(),
        }
    }

    /// The settings after this input, or what is wrong with it.
    fn take(input: &[(&str, &str)]) -> Result<Settings, String> {
        let mut draft = Draft::new(settings());
        let access = access(&draft.settings);
        let input = input.iter().copied().collect();
        match draft.take(&input, &access, &texts()) {
            Ok(()) => Ok(draft.settings),
            Err(text) => {
                assert_eq!(draft.settings, settings(), "nothing is taken");
                Err(text.get("en").expect("English").to_owned())
            }
        }
    }

    #[test]
    fn an_address_is_completed_as_by_the_released_driver() {
        for (entered, expected) in [
            ("hassio.local", "ws://hassio.local/"),
            ("hassio.local:8123", "ws://hassio.local:8123/"),
            ("192.168.1.20", "ws://192.168.1.20/"),
            (
                "192.168.1.20:8123/api/websocket",
                "ws://192.168.1.20:8123/api/websocket",
            ),
            ("[2001:db8::1]:8123/api", "ws://[2001:db8::1]:8123/api"),
            (
                "http://hassio.local:8123/a?b=c",
                "ws://hassio.local:8123/a?b=c",
            ),
            (
                " HTTPS://ha.example.com/api/websocket ",
                "wss://ha.example.com/api/websocket",
            ),
            ("ws://hassio.local:8123/api", "ws://hassio.local:8123/api"),
            ("WSS://hassio.local", "wss://hassio.local/"),
        ] {
            let url = address(entered).map(|url| url.to_string());
            assert_eq!(url.as_deref(), Ok(expected), "{entered}");
        }
    }

    #[test]
    fn an_address_that_cannot_be_used_has_a_reason() {
        for (entered, expected) in [
            ("", "error.address_missing"),
            (" \t", "error.address_missing"),
            ("ftp://ha.example.com", "error.address_scheme"),
            ("ha example com", "error.address_invalid"),
            ("http://", "error.address_invalid"),
            ("ws://host:99999/", "error.address_invalid"),
            ("host:port", "error.address_invalid"),
        ] {
            assert_eq!(address(entered), Err(expected), "{entered}");
        }
    }

    #[test]
    fn an_address_is_shown_without_its_secrets() {
        let url = Url::parse("wss://me:secret@ha.example.com:8443/api?token=x#y").expect("a URL");
        assert_eq!(shown(&url), "wss://ha.example.com:8443/api");
    }

    #[test]
    fn a_token_is_taken_without_white_space_and_an_empty_one_is_not_taken() {
        let token = |entered| take(&[("token", entered)]).expect("taken").token;
        assert_eq!(token(" new\n"), "new");
        assert_eq!(token(" \n"), TOKEN);
    }

    #[test]
    fn a_token_is_kept_although_the_address_is_wrong() {
        let mut draft = Draft::new(settings());
        let access = access(&draft.settings);
        let input = [("url", "ftp://x"), ("token", "new")].into_iter().collect();
        draft.take(&input, &access, &texts()).expect_err("a scheme");
        assert_eq!(draft.settings.token, "new");
        assert_eq!(draft.settings.url, settings().url);
        assert_eq!(draft.entered("url"), Some("ftp://x"));
    }

    #[test]
    fn an_address_of_the_remote_that_was_only_shown_is_not_taken() {
        let mut draft = Draft::new(settings());
        let provided = Access {
            url: parse_address("ws://provided.example.com/").expect("an address"),
            token: String::new(),
        };
        let input = [("url", "ws://provided.example.com/")]
            .into_iter()
            .collect();
        draft.take(&input, &provided, &texts()).expect("taken");
        assert_eq!(draft.settings.url, settings().url);
    }

    #[test]
    fn a_value_out_of_range_names_the_setting_and_the_range() {
        let error = |id, value| take(&[(id, value)]).expect_err("out of range");
        assert_eq!(
            error("request_timeout", "60"),
            "Request timeout in seconds: Enter a number from 3 to 30."
        );
        assert_eq!(
            error("max_frame_size_kb", "16385"),
            "Max WebSocket frame size (kilobyte): Enter a number from 1024 to 16384."
        );
        assert_eq!(
            error("heartbeat_interval", "4"),
            "Heartbeat interval in seconds (0 = disabled): Enter 0, or a number from 5 to 60."
        );
    }

    #[test]
    fn two_settings_have_to_fit_together() {
        let heartbeat = |interval, timeout| {
            take(&[
                ("heartbeat_interval", interval),
                ("heartbeat_timeout", timeout),
            ])
        };
        assert!(
            heartbeat("30", "30")
                .expect_err("not longer")
                .contains("heartbeat timeout")
        );
        let taken = heartbeat("30", "31").expect("taken").connection.heartbeat;
        assert_eq!((taken.interval_sec, taken.timeout_sec), (30, 31));
        // Off: the timeout has no meaning.
        let taken = heartbeat("0", "6").expect("taken").connection.heartbeat;
        assert_eq!((taken.interval_sec, taken.timeout_sec), (0, 6));

        let delays = |first, longest| {
            take(&[
                ("reconnect.duration_ms", first),
                ("reconnect.duration_max_ms", longest),
            ])
        };
        assert!(
            delays("5000", "4999")
                .expect_err("shorter")
                .contains("reconnect delay")
        );
        delays("5000", "5000").expect("taken");
    }

    #[test]
    fn all_settings_of_the_expert_page_are_taken_and_the_others_kept() {
        let taken = take(&[
            ("connection_timeout", "10"),
            ("request_timeout", "11.0"),
            ("max_frame_size_kb", "2048"),
            ("reconnect.duration_ms", "200"),
            ("reconnect.duration_max_ms", "3000"),
            ("reconnect.backoff_factor", "2.5"),
            ("heartbeat_interval", "15"),
            ("heartbeat_timeout", "50"),
            ("ping_frames", "true"),
            ("disable_cert_validation", "true"),
        ]);
        let expected = ConnectionSettings {
            connection_timeout: 10,
            request_timeout: 11,
            max_frame_size_kb: 2048,
            reconnect: Reconnect {
                duration_ms: 200,
                duration_max_ms: 3000,
                backoff_factor: 2.5,
                ..Reconnect::default()
            },
            heartbeat: Heartbeat {
                interval_sec: 15,
                timeout_sec: 50,
                ping_frames: true,
            },
            disable_cert_validation: true,
            ..ConnectionSettings::default()
        };
        assert_eq!(taken.expect("taken").connection, expected);

        let taken = take(&[("request_timeout", "10")])
            .expect("taken")
            .connection;
        let expected = ConnectionSettings {
            request_timeout: 10,
            ..ConnectionSettings::default()
        };
        assert_eq!(taken, expected);
    }
}
