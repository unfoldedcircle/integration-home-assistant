// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Conversion of Home Assistant timestamps to the clock of the host this driver is running on.
//!
//! The media player attribute `media_position_updated_at` is set by Home Assistant with the
//! clock of the Home Assistant server. The Remote expects the timestamp of a driver on the clock
//! of the driver's host, which need not agree with the server's.
//!
//! The clock difference is learned from the `state_changed` events: an event carries the time it
//! was fired on the server's clock and arrives right away, so the smallest difference between
//! arrival and fired time of the last events is the clock difference plus the network latency.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use uc_api::MediaPlayerAttribute;

/// Number of events the clock difference is taken from. Counted in events and not in time: the
/// driver doesn't get events while the Remote sleeps.
const MAX_SAMPLES: usize = 32;

/// The clock state lives longer than a Home Assistant client: a client is closed when the Remote
/// enters standby, and the entity states which the new client fetches after the wakeup are not
/// events to learn from.
pub type SharedHaClock = Arc<Mutex<HaClock>>;

/// Clock difference to the Home Assistant server and the converted media position timestamps.
#[derive(Default)]
pub struct HaClock {
    /// Arrival time minus fired time of the last events, in milliseconds.
    samples: VecDeque<i64>,
    /// Map: HA entity ID -> (timestamp of Home Assistant, converted timestamp).
    ///
    /// A timestamp is converted once: Home Assistant repeats it with every state change of the
    /// player, and the Remote takes a changed timestamp as a new position report.
    positions: HashMap<String, (String, String)>,
}

impl HaClock {
    /// Learn from an event which was fired at `ha_time` on the server's clock and arrived `now`.
    pub fn sample(&mut self, ha_time: &str, now: DateTime<Utc>) {
        let Ok(ha_time) = DateTime::parse_from_rfc3339(ha_time) else {
            return;
        };
        if self.samples.len() == MAX_SAMPLES {
            self.samples.pop_front();
        }
        self.samples
            .push_back((now - ha_time.with_timezone(&Utc)).num_milliseconds());
    }

    /// Clock of this host minus the clock of the Home Assistant server, if known.
    fn difference(&self) -> Option<Duration> {
        self.samples
            .iter()
            .min()
            .map(|ms| Duration::milliseconds(*ms))
    }

    /// Replace `media_position_updated_at` in the attributes of a media player with the same
    /// point in time on the clock of this host, never later than `now`.
    ///
    /// The value is left as it is while the clock difference isn't known, and if it is not a
    /// timestamp.
    pub fn convert_media_position(
        &mut self,
        entity_id: &str,
        attributes: &mut Map<String, Value>,
        now: DateTime<Utc>,
    ) {
        let key = MediaPlayerAttribute::MediaPositionUpdatedAt.as_ref();
        let Some(ha_value) = attributes.get(key).and_then(|v| v.as_str()) else {
            return;
        };
        if let Some((ha_cached, converted)) = self.positions.get(entity_id)
            && ha_cached == ha_value
        {
            attributes.insert(key.into(), converted.clone().into());
            return;
        }
        let (Some(difference), Ok(ha_time)) =
            (self.difference(), DateTime::parse_from_rfc3339(ha_value))
        else {
            return;
        };
        let converted = (ha_time.with_timezone(&Utc) + difference)
            .min(now)
            .to_rfc3339_opts(SecondsFormat::Millis, true);
        self.positions.insert(
            entity_id.to_string(),
            (ha_value.to_string(), converted.clone()),
        );
        attributes.insert(key.into(), converted.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const KEY: &str = "media_position_updated_at";

    fn time(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(value).unwrap().into()
    }

    fn convert(clock: &mut HaClock, ha_value: Value, now: &str) -> Value {
        let mut attributes = Map::new();
        attributes.insert(KEY.into(), ha_value);
        clock.convert_media_position("media_player.test", &mut attributes, time(now));
        attributes.remove(KEY).unwrap()
    }

    #[test]
    fn timestamp_is_kept_while_the_clock_difference_is_unknown() {
        let mut clock = HaClock::default();
        let ha_value = json!("2026-12-15T07:30:00.123456+00:00");
        assert_eq!(
            ha_value,
            convert(&mut clock, ha_value.clone(), "2026-12-15T07:35:00Z")
        );
    }

    #[test]
    fn server_clock_behind_is_converted() {
        let mut clock = HaClock::default();
        // the server's clock is 60 s behind
        clock.sample(
            "2026-12-15T07:30:10.000000+00:00",
            time("2026-12-15T07:31:10Z"),
        );
        assert_eq!(
            json!("2026-12-15T07:31:00.123Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:30:00.123456+00:00"),
                "2026-12-15T07:35:00Z"
            )
        );
    }

    #[test]
    fn server_clock_ahead_is_converted() {
        let mut clock = HaClock::default();
        // the server's clock is 60 s ahead
        clock.sample(
            "2026-12-15T07:31:10.000000+00:00",
            time("2026-12-15T07:30:10Z"),
        );
        assert_eq!(
            json!("2026-12-15T07:29:00.000Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:30:00+00:00"),
                "2026-12-15T07:35:00Z"
            )
        );
    }

    #[test]
    fn smallest_difference_of_the_events_is_used() {
        let mut clock = HaClock::default();
        // an event which was delayed by 5 s, e.g. processed after a wakeup
        clock.sample("2026-12-15T07:30:00+00:00", time("2026-12-15T07:30:05Z"));
        clock.sample(
            "2026-12-15T07:30:10+00:00",
            time("2026-12-15T07:30:10.020Z"),
        );
        clock.sample("2026-12-15T07:30:20+00:00", time("2026-12-15T07:30:23Z"));
        assert_eq!(
            json!("2026-12-15T07:30:00.020Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:30:00+00:00"),
                "2026-12-15T07:35:00Z"
            )
        );
    }

    #[test]
    fn old_events_are_forgotten() {
        let mut clock = HaClock::default();
        clock.sample("2026-12-15T07:30:00+00:00", time("2026-12-15T07:30:00Z"));
        // the server's clock was set back by 10 s
        for _ in 0..MAX_SAMPLES {
            clock.sample("2026-12-15T07:40:00+00:00", time("2026-12-15T07:40:10Z"));
        }
        assert_eq!(
            json!("2026-12-15T07:40:15.000Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:40:05+00:00"),
                "2026-12-15T07:45:00Z"
            )
        );
    }

    #[test]
    fn converted_timestamp_is_not_in_the_future() {
        let mut clock = HaClock::default();
        clock.sample("2026-12-15T07:30:00+00:00", time("2026-12-15T07:30:00Z"));
        assert_eq!(
            json!("2026-12-15T07:30:01.000Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:30:30+00:00"),
                "2026-12-15T07:30:01Z"
            )
        );
    }

    #[test]
    fn repeated_timestamp_keeps_its_converted_value() {
        let mut clock = HaClock::default();
        clock.sample(
            "2026-12-15T07:30:00+00:00",
            time("2026-12-15T07:30:00.050Z"),
        );
        let ha_value = json!("2026-12-15T07:30:00+00:00");
        let first = convert(&mut clock, ha_value.clone(), "2026-12-15T07:31:00Z");
        // a faster event changes the clock difference
        clock.sample(
            "2026-12-15T07:32:00+00:00",
            time("2026-12-15T07:32:00.010Z"),
        );
        assert_eq!(first, convert(&mut clock, ha_value, "2026-12-15T07:33:00Z"));
        // a new timestamp is converted with the new clock difference
        assert_eq!(
            json!("2026-12-15T07:33:00.010Z"),
            convert(
                &mut clock,
                json!("2026-12-15T07:33:00+00:00"),
                "2026-12-15T07:34:00Z"
            )
        );
    }

    #[test]
    fn other_values_are_kept() {
        let mut clock = HaClock::default();
        clock.sample("2026-12-15T07:30:00+00:00", time("2026-12-15T07:30:00Z"));
        clock.sample("not a time", time("2026-12-15T07:30:00Z"));
        assert_eq!(
            Value::Null,
            convert(&mut clock, Value::Null, "2026-12-15T07:31:00Z")
        );
        assert_eq!(
            json!("yesterday"),
            convert(&mut clock, json!("yesterday"), "2026-12-15T07:31:00Z")
        );
        let mut attributes = Map::new();
        clock.convert_media_position(
            "media_player.test",
            &mut attributes,
            time("2026-12-15T07:31:00Z"),
        );
        assert!(attributes.is_empty());
    }
}
