// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Numbers, input numbers and counters.
//!
//! Home Assistant rejects a value out of the range, and a counter one that is no multiple of its step.
//! So a value is rounded and limited here. An entity of the domain `number` has no service for one
//! step more or less: the new value is calculated from the current one.

use std::time::Duration;

use ha_client::{EntityState, Fields};
use serde_json::Value;
use tokio::time::Instant;
use tracing::{debug, warn};
use ucr_integration::entity::{
    CommandError, CommandHandler, Entity, EntityHandle, Number, NumberCommand, NumberDeviceClass,
    NumberDisplayMode, NumberState, NumberUpdate,
};

use super::{Commands, name, split, text};

/// The smallest step a Remote takes.
const MIN_STEP: f64 = 0.000_001;
/// The most decimal places a Remote shows: those of the smallest step.
const MAX_DECIMALS: u8 = 6;
/// A `f64` represents every decimal number with so many digits. More are artifacts of a calculation.
const SIGNIFICANT_DIGITS: usize = 15;
/// How long the value expected after a command counts, while Home Assistant has not reported it.
const EXPECTED_FOR: Duration = Duration::from_secs(2);
const TOLERANCE: f64 = 1e-9;

/// The values a number can have.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Range {
    /// None: no limit.
    min: Option<f64>,
    max: Option<f64>,
    /// The step of the Remote.
    step: f64,
    /// The step in Home Assistant, which can be smaller.
    ha_step: f64,
    decimals: u8,
}

impl Range {
    fn read(domain: &str, attributes: &Fields) -> Self {
        let get = |key: &str| attributes.get(key).and_then(Value::as_f64);
        let (min, max) = if domain == "counter" {
            (get("minimum"), get("maximum"))
        } else {
            let (min, max) = (get("min"), get("max"));
            (Some(min.unwrap_or(0.0)), Some(max.unwrap_or(100.0)))
        };
        let ha_step = get("step").filter(|step| *step > 0.0).unwrap_or(1.0);
        Self::new(min, max, ha_step)
    }

    fn new(min: Option<f64>, max: Option<f64>, ha_step: f64) -> Self {
        let step = ha_step.max(MIN_STEP);
        let shown = [step, min.unwrap_or_default(), max.unwrap_or_default()];
        Self {
            min,
            max,
            step,
            ha_step,
            decimals: shown.map(decimals).into_iter().max().unwrap_or_default(),
        }
    }

    /// Not `f64::clamp`, which panics when the limits are the wrong way round.
    fn limit(&self, value: f64) -> f64 {
        let value = self.min.map_or(value, |min| value.max(min));
        self.max.map_or(value, |max| value.min(max))
    }

    /// The value Home Assistant takes for this one. It is a multiple of the step, for a counter from 0
    /// and otherwise from the lower limit.
    fn fit(&self, value: f64, counter: bool) -> f64 {
        if counter {
            let step = self.ha_step.round().max(1.0);
            let limits = Self {
                min: self.min.map(|min| (min / step).ceil() * step),
                max: self.max.map(|max| (max / step).floor() * step),
                ..*self
            };
            return limits.limit((value / step).round() * step);
        }
        let origin = self.min.unwrap_or_default();
        let value = origin + ((value - origin) / self.step).round() * self.step;
        // Limited last: the upper limit does not have to be on the grid.
        self.limit(round(value, self.decimals))
    }
}

/// What the commands of a number need to know of it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Known {
    range: Range,
    /// The value Home Assistant last gave.
    value: Option<f64>,
    /// The value expected after the last command, and when that was sent.
    expected: Option<(f64, Instant)>,
}

impl Known {
    fn read(entity: &EntityState) -> Self {
        let value = match entity.state.as_str() {
            "unavailable" | "unknown" => None,
            state => state.parse().ok().filter(|value: &f64| value.is_finite()),
        };
        Self {
            range: Range::read(split(&entity.entity_id).0, &entity.attributes),
            value: value.map(round_significant),
            expected: None,
        }
    }

    /// Keeps the expected value until Home Assistant reports it: the report of an earlier command must
    /// not undo a later one.
    pub(super) fn follows(&mut self, before: &Self, now: Instant) {
        self.expected = before.expected.filter(|(expected, since)| {
            let reported = self.value.is_some_and(|value| is_equal(value, *expected));
            now.duration_since(*since) < EXPECTED_FOR && !reported
        });
    }

    /// The value the next step starts from.
    fn current(&self, now: Instant) -> Option<f64> {
        match self.expected {
            Some((value, since)) if now.duration_since(since) < EXPECTED_FOR => Some(value),
            _ => self.value,
        }
    }

    fn set(&self, value: f64, counter: bool) -> Call {
        let value = self.range.fit(value, counter);
        Call {
            service: "set_value",
            value: Some(value),
            expected: Some(value),
        }
    }

    /// One step up or down. `None` if the value it starts from is not known.
    fn step(&self, up: bool, step: Option<f64>, domain: &str, now: Instant) -> Option<Call> {
        let by = |step: f64| if up { step } else { -step };
        let step = step.unwrap_or(self.range.step);
        // Their services use the step of the entity.
        let has_services = matches!(domain, "input_number" | "counter");
        if has_services && is_equal(step, self.range.ha_step) {
            let next = |value| self.range.limit(value + by(self.range.ha_step));
            return Some(Call {
                service: if up { "increment" } else { "decrement" },
                value: None,
                expected: self.current(now).map(next),
            });
        }
        Some(self.set(self.current(now)? + by(step), domain == "counter"))
    }
}

/// A service call for a number.
#[derive(Debug, PartialEq)]
struct Call {
    service: &'static str,
    /// The value it sets, if the service takes one.
    value: Option<f64>,
    /// The value of the number after it, if that is known.
    expected: Option<f64>,
}

/// The entity, and what its commands need.
pub(super) fn convert(entity: &EntityState) -> (Entity<Number>, Known) {
    let known = Known::read(entity);
    let (id, given, range) = (&entity.entity_id, &entity.attributes, &known.range);
    if range.ha_step < range.step {
        debug!(
            entity_id = id,
            step = range.ha_step,
            "the step is too small for a Remote"
        );
    }
    let state = match (known.value, entity.state.as_str()) {
        (Some(_), _) => NumberState::On,
        (None, "unavailable") => NumberState::Unavailable,
        (None, state) => {
            if state != "unknown" {
                warn!(entity_id = id, state, "the state is no number");
            }
            NumberState::Unknown
        }
    };
    let update = NumberUpdate::from(state);
    let update = match known.value {
        Some(value) => update.value(value),
        None => update.no_value(),
    };
    let unit = text(given, "unit_of_measurement").filter(|unit| !unit.is_empty());
    let mut number = Number::entity(id, name(entity))
        .with_range(range.min, range.max)
        .with_step(range.step)
        .with_decimals(range.decimals)
        .with_attributes(update);
    if let Some(unit) = unit {
        number = number.with_unit(unit);
    }
    if let Some(class) = text(given, "device_class").and_then(|class| device_class(class, unit)) {
        number = number.with_device_class(class);
    }
    let mode = match text(given, "mode") {
        Some("auto") => Some(NumberDisplayMode::Auto),
        Some("slider") => Some(NumberDisplayMode::Slider),
        Some("box") => Some(NumberDisplayMode::Stepper),
        _ => None,
    };
    if let Some(mode) = mode {
        number = number.with_display_mode(mode);
    }
    (number, known)
}

/// The device class of a Remote, if it has the same one. A `sound_pressure` is a measured sound level,
/// and no `audio_level`.
fn device_class(class: &str, unit: Option<&str>) -> Option<NumberDeviceClass> {
    Some(match class {
        "battery" => NumberDeviceClass::Battery,
        "current" => NumberDeviceClass::Current,
        "duration" if matches!(unit, None | Some("ms" | "s" | "min" | "h" | "d")) => {
            NumberDeviceClass::Duration
        }
        "energy" => NumberDeviceClass::Energy,
        "humidity" => NumberDeviceClass::Humidity,
        "illuminance" => NumberDeviceClass::Illuminance,
        "power" => NumberDeviceClass::Power,
        "temperature" => NumberDeviceClass::Temperature,
        "voltage" => NumberDeviceClass::Voltage,
        _ => return None,
    })
}

/// How many decimal places this value needs, at most those a Remote shows.
fn decimals(value: f64) -> u8 {
    let is_enough = |decimals: &u8| {
        let scaled = value * 10f64.powi((*decimals).into());
        (scaled - scaled.round()).abs() < TOLERANCE * scaled.abs().max(1.0)
    };
    (0..MAX_DECIMALS).find(is_enough).unwrap_or(MAX_DECIMALS)
}

fn round(value: f64, decimals: u8) -> f64 {
    let factor = 10f64.powi(decimals.into());
    (value * factor).round() / factor
}

/// Without the artifacts of a calculation: `1.499999999999997` as `1.5`.
pub(super) fn round_significant(value: f64) -> f64 {
    let rounded = format!("{:.*e}", SIGNIFICANT_DIGITS - 1, value);
    rounded.parse().unwrap_or(value)
}

fn is_equal(a: f64, b: f64) -> bool {
    (a - b).abs() < TOLERANCE
}

/// A whole number without a fraction, which `counter.set_value` requires.
fn json(value: f64) -> Value {
    /// The largest whole number up to which a `f64` has every one.
    const EXACT: f64 = 9_007_199_254_740_991.0;
    if value.fract() == 0.0 && value.abs() <= EXACT {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole number in the range"
        )]
        let whole = value as i64;
        whole.into()
    } else {
        value.into()
    }
}

pub(super) struct Handler(pub(super) Commands);

impl CommandHandler<Number> for Handler {
    async fn command(
        &self,
        entity: &EntityHandle<Number>,
        command: NumberCommand,
    ) -> Result<(), CommandError> {
        let id = entity.id();
        let (domain, _) = split(id);
        let unknown =
            || CommandError::ServiceUnavailable(format!("Current value of {id} is not known"));
        let now = Instant::now();
        let (call, before) = {
            let mut kept = self.0.kept();
            let number = kept.numbers.get_mut(id).ok_or_else(unknown)?;
            let call = match command {
                // Home Assistant does not take the time for a change.
                NumberCommand::SetValue { value, .. } => number.set(value, domain == "counter"),
                NumberCommand::Increment { step, .. } | NumberCommand::Decrement { step, .. } => {
                    if step.is_some_and(|step| step <= 0.0) {
                        let reason = "invalid parameter: step has to be above 0";
                        return Err(CommandError::BadRequest(reason.into()));
                    }
                    let up = matches!(command, NumberCommand::Increment { .. });
                    number.step(up, step, domain, now).ok_or_else(unknown)?
                }
                other => return Err(CommandError::NotImplemented(other.name().into())),
            };
            let before = number.expected;
            // Before it is sent: the report of Home Assistant can be faster than the way back.
            if let Some(expected) = call.expected {
                number.expected = Some((expected, now));
            }
            (call, before)
        };
        let data = |value| Fields::from_iter([("value".to_owned(), json(value))]);
        let sent = self.0.call(id, call.service, call.value.map(data)).await;
        if sent.is_err()
            && let Some(number) = self.0.kept().numbers.get_mut(id)
        {
            number.expected = before;
        }
        sent
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::entities::tests::state;

    fn read(id: &str, value: &str, given: Value) -> (Value, Known) {
        let (entity, known) = convert(&state(id, value, given));
        (entity.definition(), known)
    }

    #[test]
    fn the_range_the_step_and_the_decimals_are_the_options() {
        for (id, given, expected) in [
            (
                "number.a",
                json!({"min": 0, "max": 100, "step": 1.0, "mode": "auto", "unit_of_measurement": "%"}),
                json!({"min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0, "unit": "%", "display_mode": "auto"}),
            ),
            (
                "input_number.a",
                json!({"min": -5.0, "max": 5.0, "step": 0.5, "mode": "slider", "unit_of_measurement": ""}),
                json!({"min": -5.0, "max": 5.0, "step": 0.5, "decimals": 1, "display_mode": "slider"}),
            ),
            (
                "number.a",
                json!({"min": 0, "max": 1, "step": 0.001, "mode": "box"}),
                json!({"min": 0.0, "max": 1.0, "step": 0.001, "decimals": 3, "display_mode": "stepper"}),
            ),
            (
                "number.a",
                json!({"min": 0, "max": 1, "step": 0.000_000_1, "mode": "other"}),
                json!({"min": 0.0, "max": 1.0, "step": 0.000_001, "decimals": 6}),
            ),
            (
                "number.a",
                json!({"step": 0}),
                json!({"min": 0.0, "max": 100.0, "step": 1.0, "decimals": 0}),
            ),
            (
                "number.a",
                json!({"min": 0.25, "max": 9.5, "step": 1}),
                json!({"min": 0.25, "max": 9.5, "step": 1.0, "decimals": 2}),
            ),
            (
                "counter.a",
                json!({"step": 2, "minimum": 0, "maximum": 10}),
                json!({"min": 0.0, "max": 10.0, "step": 2.0, "decimals": 0}),
            ),
            (
                "counter.a",
                json!({"min": 5, "max": 6, "minimum": null, "maximum": 20}),
                json!({"min": null, "max": 20.0, "step": 1.0, "decimals": 0}),
            ),
        ] {
            let (definition, _) = read(id, "5", given.clone());
            assert_eq!(definition["options"], expected, "{id} {given}");
            assert_eq!(definition["features"], json!(["value"]));
            assert_eq!(definition.get("device_class"), None);
        }
    }

    #[test]
    fn the_device_class_is_one_the_remote_has() {
        for (class, unit, expected) in [
            ("battery", json!("%"), json!("battery")),
            ("current", json!("A"), json!("current")),
            ("duration", json!("min"), json!("duration")),
            ("duration", json!(null), json!("duration")),
            ("duration", json!("μs"), json!(null)),
            ("energy", json!("Wh"), json!("energy")),
            ("humidity", json!("%"), json!("humidity")),
            ("illuminance", json!("lx"), json!("illuminance")),
            ("power", json!("kW"), json!("power")),
            ("temperature", json!("°F"), json!("temperature")),
            ("voltage", json!("V"), json!("voltage")),
            ("sound_pressure", json!("dB"), json!(null)),
            ("volume", json!("L"), json!(null)),
            ("", json!(null), json!(null)),
        ] {
            let given = json!({"device_class": class, "unit_of_measurement": unit});
            let (definition, _) = read("number.a", "5", given);
            assert_eq!(definition["device_class"], expected, "{class} {unit}");
            assert_eq!(definition["options"]["unit"], unit, "{class} {unit}");
        }
    }

    #[test]
    fn the_value_is_the_state() {
        for (value, expected) in [
            ("0", Some(0.0)),
            ("23.0", Some(23.0)),
            ("-7.5", Some(-7.5)),
            ("0.30000000000000004", Some(0.3)),
            ("1.499999999999997", Some(1.5)),
            ("0.1234567", Some(0.123_456_7)),
            ("1.2345678901235e+17", Some(1.234_567_890_123_5e17)),
            ("unavailable", None),
            ("unknown", None),
            ("text", None),
            ("", None),
            ("NaN", None),
            ("inf", None),
        ] {
            assert_eq!(
                read("number.a", value, json!({})).1.value,
                expected,
                "{value}"
            );
        }
    }

    #[test]
    fn the_decimals_a_value_needs() {
        for (value, expected) in [
            (1.0, 0),
            (0.5, 1),
            (0.1, 1),
            (0.1 * 3.0, 1),
            (0.25, 2),
            (0.001, 3),
            (0.000_001, 6),
            (0.000_000_1, 6),
            (1_000_000.0, 0),
            (1.0 / 3.0, 6),
        ] {
            assert_eq!(decimals(value), expected, "{value}");
        }
    }

    fn number(min: Option<f64>, max: Option<f64>, step: f64, value: Option<f64>) -> Known {
        Known {
            range: Range::new(min, max, step),
            value,
            expected: None,
        }
    }

    fn percent(value: Option<f64>) -> Known {
        number(Some(0.0), Some(100.0), 1.0, value)
    }

    #[test]
    fn a_value_is_rounded_to_the_step_and_within_the_range() {
        let (low, high) = (Some(0.0), Some(100.0));
        for (min, max, step, value, expected) in [
            (low, high, 1.0, 42.0, 42.0),
            (low, high, 1.0, 42.4, 42.0),
            (low, high, 1.0, 42.6, 43.0),
            (low, high, 1.0, 101.0, 100.0),
            (low, high, 1.0, -1.0, 0.0),
            (Some(-5.0), Some(5.0), 0.5, 1.3, 1.5),
            // The grid starts at the lower limit, and the upper one does not have to be on it.
            (Some(1.0), Some(9.0), 2.0, 4.9, 5.0),
            (low, Some(2.5), 1.0, 2.6, 2.5),
            (low, Some(1.0), 0.1, 0.1 + 0.2, 0.3),
            (None, None, 1.0, -1234.3, -1234.0),
            // The wrong way round: no panic.
            (Some(10.0), Some(0.0), 1.0, 5.0, 0.0),
        ] {
            let number = number(min, max, step, None);
            let call = number.set(value, false);
            assert_eq!(call.service, "set_value");
            assert_eq!(call.value, Some(expected), "{value} in {:?}", number.range);
            assert_eq!(call.expected, call.value);
        }
    }

    #[test]
    fn a_counter_takes_multiples_of_its_step() {
        let odd = (Some(1.0), Some(9.0), 2.0);
        for ((min, max, step), value, expected) in [
            (odd, 5.0, 6.0),
            (odd, 4.9, 4.0),
            (odd, 0.0, 2.0),
            (odd, 10.0, 8.0),
            ((None, None, 1.0), 1_000_001.4, 1_000_001.0),
            ((Some(0.0), Some(100.0), 1.0), 42.6, 43.0),
        ] {
            let call = number(min, max, step, None).set(value, true);
            assert_eq!(call.value, Some(expected), "{value}");
        }
    }

    #[test]
    fn a_step_uses_the_service_of_the_entity_or_sets_a_value() {
        let set = |value| ("set_value", Some(value), Some(value));
        let half = number(Some(0.0), Some(10.0), 0.5, Some(2.0));
        // The service would use the step of Home Assistant.
        let fine = number(Some(0.0), Some(1.0), 0.000_000_1, Some(0.5));
        let (middle, top) = (percent(Some(50.0)), percent(Some(100.0)));
        let below = number(None, Some(0.0), 1.0, Some(-3.0));
        for (domain, number, up, step, expected) in [
            (
                "input_number",
                &middle,
                true,
                None,
                ("increment", None, Some(51.0)),
            ),
            (
                "counter",
                &middle,
                false,
                None,
                ("decrement", None, Some(49.0)),
            ),
            (
                "input_number",
                &top,
                true,
                None,
                ("increment", None, Some(100.0)),
            ),
            (
                "input_number",
                &percent(None),
                true,
                None,
                ("increment", None, None),
            ),
            (
                "input_number",
                &half,
                true,
                Some(0.5),
                ("increment", None, Some(2.5)),
            ),
            ("input_number", &fine, true, None, set(0.500_001)),
            ("input_number", &middle, true, Some(5.0), set(55.0)),
            ("counter", &middle, false, Some(5.0), set(45.0)),
            ("counter", &below, true, Some(5.0), set(0.0)),
            ("counter", &below, false, Some(5.0), set(-8.0)),
            ("number", &middle, true, None, set(51.0)),
            ("number", &middle, false, None, set(49.0)),
            ("number", &middle, true, Some(10.0), set(60.0)),
            ("number", &middle, true, Some(0.4), set(50.0)),
            ("number", &middle, true, Some(0.6), set(51.0)),
            ("number", &middle, false, Some(100.0), set(0.0)),
            ("number", &half, true, None, set(2.5)),
        ] {
            let call = number.step(up, step, domain, Instant::now());
            let call = call.map(|call| (call.service, call.value, call.expected));
            assert_eq!(call, Some(expected), "{domain} {up} {step:?}");
        }
        for (domain, step) in [("number", None), ("counter", Some(5.0))] {
            assert_eq!(percent(None).step(true, step, domain, Instant::now()), None);
        }
    }

    #[test]
    fn the_expected_value_counts_for_two_seconds_or_until_it_is_reported() {
        let now = Instant::now();
        let mut before = percent(Some(50.0));
        before.expected = Some((60.0, now));
        let short = now + Duration::from_millis(1999);
        let long = now + EXPECTED_FOR;
        assert_eq!(before.current(short), Some(60.0));
        assert_eq!(before.current(long), Some(50.0));
        // The report of an earlier command, of this one, and one that is late.
        for (reported, when, expected) in [
            (Some(55.0), short, Some((60.0, now))),
            (None, short, Some((60.0, now))),
            (Some(60.0), short, None),
            (Some(55.0), long, None),
        ] {
            let mut number = percent(reported);
            number.follows(&before, when);
            assert_eq!(number.expected, expected, "{reported:?}");
        }
    }

    #[test]
    fn a_whole_number_is_sent_without_a_fraction() {
        for (value, expected) in [(42.0, "42"), (-3.0, "-3"), (0.5, "0.5"), (1e18, "1e+18")] {
            assert_eq!(json(value).to_string(), expected);
        }
    }
}
