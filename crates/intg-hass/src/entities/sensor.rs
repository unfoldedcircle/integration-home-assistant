// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Sensors and binary sensors. They have no commands.

use ha_client::{EntityState, Fields};
use ucr_integration::entity::{
    Entity, Sensor, SensorDeviceClass, SensorState, SensorUpdate, SensorValue,
};

use super::number::round_significant;
use super::{name, split, text};
use crate::display::Display;

/// The device classes of Home Assistant whose state is not a number.
const NOT_NUMERIC: [&str; 4] = ["date", "enum", "timestamp", "uptime"];
/// Those whose state is a number.
///
/// See <https://www.home-assistant.io/integrations/sensor/#device-class>
const NUMERIC: [&str; 58] = [
    "absolute_humidity",
    "apparent_power",
    "aqi",
    "area",
    "atmospheric_pressure",
    "battery",
    "blood_glucose_concentration",
    "carbon_monoxide",
    "carbon_dioxide",
    "conductivity",
    "current",
    "data_rate",
    "data_size",
    "distance",
    "duration",
    "energy",
    "energy_distance",
    "energy_storage",
    "frequency",
    "gas",
    "humidity",
    "illuminance",
    "irradiance",
    "moisture",
    "monetary",
    "nitrogen_dioxide",
    "nitrogen_monoxide",
    "nitrous_oxide",
    "ozone",
    "ph",
    "pm1",
    "pm10",
    "pm25",
    "pm4",
    "power_factor",
    "power",
    "precipitation",
    "precipitation_intensity",
    "pressure",
    "radon",
    "reactive_energy",
    "reactive_power",
    "signal_strength",
    "sound_pressure",
    "speed",
    "sulphur_dioxide",
    "temperature",
    "temperature_delta",
    "volatile_organic_compounds",
    "volatile_organic_compounds_parts",
    "voltage",
    "volume",
    "volume_storage",
    "volume_flow_rate",
    "water",
    "weight",
    "wind_direction",
    "wind_speed",
];
/// The units of a time span a Remote knows.
const DURATION_UNITS: [&str; 5] = ["ms", "s", "min", "h", "d"];
/// Home Assistant shows an amount of money with at least two decimal places.
const MONETARY_DECIMALS: u32 = 2;
/// The most decimal places a Remote shows.
const MAX_DECIMALS: u8 = 6;

const UNIT: &str = "unit_of_measurement";

pub(super) fn convert(entity: &EntityState, display: &Display) -> Entity<Sensor> {
    let id = &entity.entity_id;
    let sensor = Sensor::entity(id, name(entity));
    if split(id).0 == "binary_sensor" {
        return sensor
            .with_device_class(SensorDeviceClass::Binary)
            .with_attributes(binary_attributes(entity));
    }
    let class = text(&entity.attributes, "device_class");
    let unit = text(&entity.attributes, UNIT);
    let precision = display.precision(id);
    let sensor = sensor.with_attributes(attributes(entity, class, unit, display));
    let known = match class {
        Some("battery") => Some(SensorDeviceClass::Battery),
        Some("current") => Some(SensorDeviceClass::Current),
        Some("energy") => Some(SensorDeviceClass::Energy),
        Some("humidity") => Some(SensorDeviceClass::Humidity),
        Some("power") => Some(SensorDeviceClass::Power),
        Some("temperature") => Some(SensorDeviceClass::Temperature),
        Some("voltage") => Some(SensorDeviceClass::Voltage),
        Some("duration") if unit.is_some_and(|unit| DURATION_UNITS.contains(&unit)) => {
            Some(SensorDeviceClass::Duration)
        }
        // The Remote formats these: they have no decimal places.
        Some("date") => return sensor.with_device_class(SensorDeviceClass::Date),
        Some("timestamp" | "uptime") => {
            return sensor.with_device_class(SensorDeviceClass::Timestamp);
        }
        _ => None,
    };
    let sensor = match known {
        Some(known) => sensor.with_device_class(known),
        None => custom(sensor, class, unit),
    };
    let default = (class == Some("monetary")).then_some(MONETARY_DECIMALS);
    match precision.or(default) {
        Some(decimals) => {
            let decimals = u8::try_from(decimals).unwrap_or(u8::MAX);
            sensor.with_decimals(decimals.min(MAX_DECIMALS))
        }
        None => sensor,
    }
}

/// A sensor a Remote has no device class for: the class is its label.
fn custom(sensor: Entity<Sensor>, class: Option<&str>, unit: Option<&str>) -> Entity<Sensor> {
    let sensor = sensor.with_device_class(SensorDeviceClass::Custom);
    let sensor = match class.and_then(label) {
        Some(label) => sensor.with_custom_label(label),
        None => sensor,
    };
    match unit {
        Some(unit) => sensor.with_custom_unit(unit),
        None => sensor,
    }
}

/// `atmospheric_pressure` as `Atmospheric pressure`. `None` for an empty text.
fn label(class: &str) -> Option<String> {
    let class = class.replace('_', " ");
    let mut rest = class.chars();
    let first = rest.next()?;
    Some(first.to_uppercase().chain(rest).collect())
}

/// The state and the value: a sensor without a value is told so, and does not keep the last one.
fn update(state: &str, value: impl FnOnce() -> SensorValue) -> SensorUpdate {
    match state {
        "unavailable" => SensorUpdate::from(SensorState::Unavailable).no_value(),
        "unknown" => SensorUpdate::from(SensorState::Unknown).no_value(),
        _ => SensorUpdate::from(SensorState::On).value(value()),
    }
}

/// The unit of a binary sensor is its device class: it decides how the Remote names on and off.
fn binary_attributes(entity: &EntityState) -> SensorUpdate {
    let state = entity.state.as_str();
    let update = update(state, || state.into());
    let class = text(&entity.attributes, "device_class").map(str::to_lowercase);
    match class.filter(|class| class != "none") {
        Some(class) => update.unit(class),
        None => update,
    }
}

fn attributes(
    entity: &EntityState,
    class: Option<&str>,
    unit: Option<&str>,
    display: &Display,
) -> SensorUpdate {
    let (id, state) = (entity.entity_id.as_str(), entity.state.as_str());
    let update = update(state, || {
        let numeric = is_numeric(&entity.attributes, class, display.precision(id).is_some());
        if let Some(number) = state.parse().ok().filter(|value: &f64| value.is_finite())
            && numeric
        {
            return round_significant(number).into();
        }
        // The Remote formats a date and a time.
        let translated = match class {
            Some("date" | "timestamp" | "uptime") => None,
            _ => display.text(id, class, state),
        };
        translated.unwrap_or(state).into()
    });
    match unit {
        Some(unit) => update.unit(unit),
        None => update,
    }
}

/// Whether Home Assistant expects a number, by its own rules. It always sends the state as text.
fn is_numeric(attributes: &Fields, class: Option<&str>, has_precision: bool) -> bool {
    let given = |key: &str| attributes.get(key).is_some_and(|value| !value.is_null());
    match class {
        Some(class) if NOT_NUMERIC.contains(&class) => false,
        Some(class) if NUMERIC.contains(&class) => true,
        _ => given("state_class") || given(UNIT) || has_precision,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::display::tests::display;
    use crate::entities::tests::state;

    fn definition(id: &str, attributes: Value) -> Value {
        convert(&state(id, "1", attributes), &display()).definition()
    }

    #[test]
    fn the_device_class_and_the_options() {
        let sensor = "sensor.a";
        for (id, given, class, options) in [
            (
                sensor,
                json!({"device_class": "battery"}),
                "battery",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "current"}),
                "current",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "energy"}),
                "energy",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "humidity"}),
                "humidity",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "power"}),
                "power",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "voltage"}),
                "voltage",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "temperature", "unit_of_measurement": "°F"}),
                "temperature",
                json!(null),
            ),
            (sensor, json!({"device_class": "date"}), "date", json!(null)),
            (
                sensor,
                json!({"device_class": "timestamp"}),
                "timestamp",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "uptime"}),
                "timestamp",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "duration", "unit_of_measurement": "min"}),
                "duration",
                json!(null),
            ),
            (
                sensor,
                json!({"device_class": "duration", "unit_of_measurement": "μs"}),
                "custom",
                json!({"custom_label": "Duration", "custom_unit": "μs"}),
            ),
            (
                sensor,
                json!({"device_class": "duration"}),
                "custom",
                json!({"custom_label": "Duration"}),
            ),
            (
                sensor,
                json!({"device_class": "atmospheric_pressure", "unit_of_measurement": "hPa"}),
                "custom",
                json!({"custom_label": "Atmospheric pressure", "custom_unit": "hPa"}),
            ),
            (
                sensor,
                json!({"device_class": "monetary", "unit_of_measurement": "CHF"}),
                "custom",
                json!({"custom_label": "Monetary", "custom_unit": "CHF", "decimals": 2}),
            ),
            (sensor, json!({}), "custom", json!(null)),
            (sensor, json!({"device_class": ""}), "custom", json!(null)),
            (
                "sensor.energy",
                json!({"device_class": "energy"}),
                "energy",
                json!({"decimals": 2}),
            ),
            (
                "sensor.energy",
                json!({"device_class": "monetary"}),
                "custom",
                json!({"custom_label": "Monetary", "decimals": 2}),
            ),
            (
                "sensor.energy",
                json!({"device_class": "date"}),
                "date",
                json!(null),
            ),
            (
                "sensor.energy",
                json!({"device_class": "uptime"}),
                "timestamp",
                json!(null),
            ),
            (
                "binary_sensor.door",
                json!({"device_class": "door"}),
                "binary",
                json!(null),
            ),
        ] {
            let definition = definition(id, given.clone());
            assert_eq!(definition["device_class"], class, "{id} {given}");
            assert_eq!(definition["options"], options, "{id} {given}");
        }
    }

    #[test]
    fn the_decimals_are_at_most_six() {
        for (precision, expected) in [(0, 0), (6, 6), (8, 6), (300, 6)] {
            let list = json!({"entities": [{"ei": "sensor.a", "dp": precision}]});
            let sensor = convert(&state("sensor.a", "1", json!({})), &Display::parse(&list));
            assert_eq!(
                sensor.definition()["options"],
                json!({"decimals": expected})
            );
        }
        let list = Display::parse(&json!({"entities": [{"ei": "sensor.a", "dp": 3}]}));
        let money = state("sensor.a", "1", json!({"device_class": "monetary"}));
        let expected = json!({"custom_label": "Monetary", "decimals": 3});
        assert_eq!(convert(&money, &list).definition()["options"], expected);
    }

    fn read(id: &str, value: &str, given: &Value) -> SensorUpdate {
        let entity = state(id, value, given.clone());
        if id.starts_with("binary") {
            return binary_attributes(&entity);
        }
        let class = text(&entity.attributes, "device_class");
        let unit = text(&entity.attributes, UNIT);
        attributes(&entity, class, unit, &display())
    }

    #[test]
    fn a_value_is_a_number_when_home_assistant_expects_one() {
        let on = |value: SensorValue| SensorUpdate::from(SensorState::On).value(value);
        for (id, value, given, expected) in [
            (
                "sensor.a",
                "1.499999999999997",
                json!({"state_class": "measurement"}),
                1.5.into(),
            ),
            (
                "sensor.a",
                "23.0",
                json!({"device_class": "temperature"}),
                23.into(),
            ),
            (
                "sensor.a",
                "-7",
                json!({"device_class": "temperature"}),
                (-7).into(),
            ),
            (
                "sensor.a",
                "1.2345678901235e+17",
                json!({"state_class": "x"}),
                1.234_567_890_123_5e17.into(),
            ),
            // Only because of its precision.
            ("sensor.energy", "12.5", json!({}), 12.5.into()),
            // No number.
            (
                "sensor.a",
                "n/a",
                json!({"device_class": "temperature"}),
                "n/a".into(),
            ),
            (
                "sensor.a",
                "nan",
                json!({"device_class": "temperature"}),
                "nan".into(),
            ),
            (
                "sensor.a",
                "inf",
                json!({"device_class": "temperature"}),
                "inf".into(),
            ),
            // Not expected to be one.
            ("sensor.a", "1.10", json!({}), "1.10".into()),
            (
                "sensor.a",
                "08001",
                json!({"unit_of_measurement": null}),
                "08001".into(),
            ),
            (
                "sensor.a",
                "1",
                json!({"device_class": "enum", "state_class": "x"}),
                "1".into(),
            ),
            (
                "sensor.energy",
                "1",
                json!({"device_class": "date"}),
                "1".into(),
            ),
            (
                "sensor.a",
                "1.10",
                json!({"device_class": "firmware"}),
                "1.10".into(),
            ),
            (
                "binary_sensor.a",
                "1",
                json!({"state_class": "x"}),
                "1".into(),
            ),
        ] {
            assert_eq!(
                read(id, value, &given),
                on(expected),
                "{id} {value} {given}"
            );
        }
        let class = json!({"device_class": "firmware", "unit_of_measurement": "x"});
        assert_eq!(read("sensor.a", "1.10", &class), on(1.1.into()).unit("x"));
    }

    #[test]
    fn without_a_value_it_is_withdrawn_and_the_unit_stays() {
        let given = json!({"device_class": "Door", "unit_of_measurement": "W"});
        let gone = SensorUpdate::from(SensorState::Unavailable).no_value();
        let unknown = SensorUpdate::from(SensorState::Unknown).no_value();
        assert_eq!(
            read("sensor.a", "unavailable", &given),
            gone.clone().unit("W")
        );
        assert_eq!(read("sensor.a", "unknown", &given), unknown.unit("W"));
        assert_eq!(
            read("binary_sensor.a", "unavailable", &given),
            gone.unit("door")
        );
    }

    #[test]
    fn a_binary_sensor_has_its_class_as_unit() {
        let on = |value: &str| SensorUpdate::from(SensorState::On).value(value);
        for (value, given, expected) in [
            ("on", json!({"device_class": "door"}), on("on").unit("door")),
            ("off", json!({"device_class": "None"}), on("off")),
            ("off", json!({"unit_of_measurement": "W"}), on("off")),
            // Never translated.
            ("idle", json!({}), on("idle")),
        ] {
            assert_eq!(
                read("binary_sensor.a", value, &given),
                expected,
                "{value} {given}"
            );
        }
    }

    #[test]
    fn a_text_is_translated_but_no_date() {
        let on = |value: &str| SensorUpdate::from(SensorState::On).value(value);
        for (id, value, class, expected) in [
            (
                "sensor.vacuum_error",
                "lidar_blocked",
                json!("enum"),
                "LiDAR blockiert",
            ),
            ("sensor.a", "idle", json!("enum"), "Leerlauf (Klasse)"),
            ("sensor.a", "idle", json!("temperature"), "Leerlauf"),
            ("sensor.a", "printing", json!(null), "printing"),
            ("sensor.a", "2026-11-15", json!("date"), "2026-11-15"),
            ("sensor.a", "idle", json!("timestamp"), "idle"),
            ("sensor.a", "idle", json!("uptime"), "idle"),
        ] {
            let given = json!({"device_class": class});
            assert_eq!(
                read(id, value, &given),
                on(expected),
                "{id} {value} {class}"
            );
        }
    }
}
