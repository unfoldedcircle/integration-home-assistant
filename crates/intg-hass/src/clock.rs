// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The clock of the Home Assistant server against the one of this host.
//!
//! Home Assistant gives the time of a media position on the clock of its server. A Remote expects it on
//! the clock of the driver's host, which can be another one.
//!
//! The difference is learned from the events: one carries the time at which it was fired, and arrives
//! right after it. So the smallest delay of the last events is the difference of the clocks and the
//! latency of the network.

use std::collections::{HashMap, VecDeque};

use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime, UtcOffset};

/// How many events the difference is taken from. They are counted, and not limited in time: there are no
/// events while the Remote sleeps.
const MAX_DELAYS: usize = 32;

/// The difference of the clocks, and the converted times.
///
/// It is kept from one connection to the next: after a standby the states come before the first event.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    /// The arrival minus the time of the last events, in milliseconds.
    delays: VecDeque<i64>,
    /// For each media player, the last time of Home Assistant and what it was converted to.
    ///
    /// A time is converted once: Home Assistant repeats it with every change of the player, and a
    /// Remote takes another time as a new position.
    converted: HashMap<String, (String, String)>,
}

impl Clock {
    /// An event that was fired at this time of the server has arrived `now`.
    pub(crate) fn learn(&mut self, fired: OffsetDateTime, now: OffsetDateTime) {
        let Ok(delay) = i64::try_from((now - fired).whole_milliseconds()) else {
            return;
        };
        if self.delays.len() == MAX_DELAYS {
            self.delays.pop_front();
        }
        self.delays.push_back(delay);
    }

    /// The time of a media position on the clock of this host, never later than `now`.
    ///
    /// It stays as it is while the difference is not known, and if it is no date-time.
    pub(crate) fn convert(&mut self, entity_id: &str, time: &str, now: OffsetDateTime) -> String {
        if let Some((given, converted)) = self.converted.get(entity_id)
            && given == time
        {
            return converted.clone();
        }
        let Some(converted) = self.on_this_host(time, now) else {
            return time.to_owned();
        };
        let kept = (time.to_owned(), converted.clone());
        self.converted.insert(entity_id.to_owned(), kept);
        converted
    }

    fn on_this_host(&self, time: &str, now: OffsetDateTime) -> Option<String> {
        let difference = Duration::milliseconds(*self.delays.iter().min()?);
        let time = OffsetDateTime::parse(time, &Rfc3339).ok()?;
        let time = time.checked_to_offset(UtcOffset::UTC)?;
        // What is out of the range of a date is in the far future, or no time of a position.
        let time = time.checked_add(difference).unwrap_or(now).min(now);
        Some(timestamp(time))
    }

    /// Forgets the times of the players that are gone.
    pub(crate) fn retain(&mut self, offered: impl Fn(&str) -> bool) {
        self.converted.retain(|id, _| offered(id));
    }
}

/// In the form a Remote takes: UTC with milliseconds.
fn timestamp(time: OffsetDateTime) -> String {
    let time = time.to_offset(UtcOffset::UTC);
    let (year, month, day) = time.to_calendar_date();
    let (hour, minute, second, milli) = time.to_hms_milli();
    let month = u8::from(month);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: &str = "media_player.living_room";

    fn time(value: &str) -> OffsetDateTime {
        OffsetDateTime::parse(value, &Rfc3339).expect("a time")
    }

    /// A clock that got events: when each was fired, and when it arrived.
    fn clock(events: &[(&str, &str)]) -> Clock {
        let mut clock = Clock::default();
        for (fired, now) in events {
            clock.learn(time(fired), time(now));
        }
        clock
    }

    fn convert(clock: &mut Clock, value: &str, now: &str) -> String {
        clock.convert(PLAYER, value, time(now))
    }

    #[test]
    fn a_time_is_kept_while_the_difference_is_not_known() {
        let given = "2026-12-15T07:30:00.123456+00:00";
        let mut clock = Clock::default();
        assert_eq!(convert(&mut clock, given, "2026-12-15T07:35:00Z"), given);
        // It is converted as soon as the difference is known.
        clock.learn(time("2026-12-15T07:35:00Z"), time("2026-12-15T07:36:00Z"));
        assert_eq!(
            convert(&mut clock, given, "2026-12-15T07:36:00Z"),
            "2026-12-15T07:31:00.123Z"
        );
    }

    #[test]
    fn a_time_of_a_server_behind_or_ahead_is_converted() {
        let mut behind = clock(&[("2026-12-15T07:30:10.000000+00:00", "2026-12-15T07:31:10Z")]);
        assert_eq!(
            convert(
                &mut behind,
                "2026-12-15T07:30:00.123456+00:00",
                "2026-12-15T07:35:00Z"
            ),
            "2026-12-15T07:31:00.123Z"
        );
        let mut ahead = clock(&[("2026-12-15T07:31:10.000000+00:00", "2026-12-15T07:30:10Z")]);
        assert_eq!(
            convert(
                &mut ahead,
                "2026-12-15T07:30:00+00:00",
                "2026-12-15T07:35:00Z"
            ),
            "2026-12-15T07:29:00.000Z"
        );
    }

    #[test]
    fn the_smallest_delay_of_the_events_counts() {
        // The first one was read late, such as after a wake-up.
        let mut clock = clock(&[
            ("2026-12-15T07:30:00+00:00", "2026-12-15T07:30:05Z"),
            ("2026-12-15T07:30:10+00:00", "2026-12-15T07:30:10.020Z"),
            ("2026-12-15T07:30:20+00:00", "2026-12-15T07:30:23Z"),
        ]);
        assert_eq!(
            convert(
                &mut clock,
                "2026-12-15T07:30:00+00:00",
                "2026-12-15T07:35:00Z"
            ),
            "2026-12-15T07:30:00.020Z"
        );
    }

    #[test]
    fn old_events_are_forgotten() {
        let mut events = vec![("2026-12-15T07:30:00+00:00", "2026-12-15T07:30:00Z")];
        // The clock of the server was set back by 10 seconds.
        let late = ("2026-12-15T07:40:00+00:00", "2026-12-15T07:40:10Z");
        events.extend([late; MAX_DELAYS - 1]);
        let (given, now) = ("2026-12-15T07:40:05+00:00", "2026-12-15T07:45:00Z");
        let mut before = clock(&events);
        assert_eq!(convert(&mut before, given, now), "2026-12-15T07:40:05.000Z");
        events.push(late);
        let mut after = clock(&events);
        assert_eq!(convert(&mut after, given, now), "2026-12-15T07:40:15.000Z");
        assert_eq!(after.delays.len(), MAX_DELAYS);
    }

    #[test]
    fn a_converted_time_is_not_in_the_future() {
        let mut clock = clock(&[("2026-12-15T07:30:00+00:00", "2026-12-15T07:30:00Z")]);
        for given in ["2026-12-15T07:30:30+00:00", "9999-12-31T23:59:59+00:00"] {
            assert_eq!(
                convert(&mut clock, given, "2026-12-15T07:30:01Z"),
                "2026-12-15T07:30:01.000Z"
            );
        }
    }

    #[test]
    fn a_time_at_the_end_of_the_calendar_does_not_panic() {
        let now = "2026-12-15T07:31:00Z";
        let mut clock = clock(&[("2026-12-15T07:30:00+00:00", now)]);
        assert_eq!(
            convert(&mut clock, "9999-12-31T23:59:59+00:00", now),
            "2026-12-15T07:31:00.000Z"
        );
        let last = "9999-12-31T23:59:59-23:59";
        assert_eq!(convert(&mut clock, last, now), last);
    }

    #[test]
    fn a_repeated_time_keeps_its_converted_value() {
        let mut clock = clock(&[("2026-12-15T07:30:00+00:00", "2026-12-15T07:30:00.050Z")]);
        let given = "2026-12-15T07:30:00+00:00";
        let first = convert(&mut clock, given, "2026-12-15T07:31:00Z");
        assert_eq!(first, "2026-12-15T07:30:00.050Z");
        // A faster event changes the difference.
        clock.learn(
            time("2026-12-15T07:32:00+00:00"),
            time("2026-12-15T07:32:00.010Z"),
        );
        assert_eq!(convert(&mut clock, given, "2026-12-15T07:33:00Z"), first);
        assert_eq!(
            convert(
                &mut clock,
                "2026-12-15T07:33:00+00:00",
                "2026-12-15T07:34:00Z"
            ),
            "2026-12-15T07:33:00.010Z"
        );
        // Forgotten with the player: converted with the difference of now.
        clock.retain(|id| id != PLAYER);
        assert_eq!(
            convert(&mut clock, given, "2026-12-15T07:34:00Z"),
            "2026-12-15T07:30:00.010Z"
        );
    }

    #[test]
    fn what_is_no_date_time_is_kept() {
        let mut clock = clock(&[("2026-12-15T07:30:00+00:00", "2026-12-15T07:30:00Z")]);
        for other in ["yesterday", "", "2026-12-15T07:30:00", "1797319800.5"] {
            assert_eq!(convert(&mut clock, other, "2026-12-15T07:31:00Z"), other);
        }
    }

    #[test]
    fn a_time_with_another_offset_is_given_in_utc() {
        let mut clock = clock(&[("2026-12-15T08:30:00+01:00", "2026-12-15T07:30:00Z")]);
        assert_eq!(
            convert(
                &mut clock,
                "2026-01-02T00:30:00.5+01:00",
                "2026-12-15T07:31:00Z"
            ),
            "2026-01-01T23:30:00.500Z"
        );
    }
}
