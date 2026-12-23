// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The heartbeat: its settings, and when a ping message is due or has stayed unanswered.

use std::time::{Duration, Instant};

/// How a connection is watched.
///
/// An interval of 0 switches every kind off. A timeout of 0 never ends a connection that is
/// watched with ping messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heartbeat {
    /// Not at all: a silent peer is not noticed.
    Off,
    /// With `ping` messages of the Home Assistant API, sent and judged by the core.
    Api {
        /// The time from one ping to the next.
        interval: Duration,
        /// How long the last `pong`, or the opening of the connection, may be ago when a ping is
        /// due.
        timeout: Duration,
    },
    /// With WebSocket ping frames, sent and judged by the transport.
    PingFrames {
        /// The time from one ping to the next.
        interval: Duration,
        /// The time the unanswered pings have to cover, see [`Heartbeat::missed_pongs`].
        timeout: Duration,
    },
}

impl Heartbeat {
    /// The heartbeat for the three settings of a connection.
    #[must_use]
    pub fn new(interval: Duration, timeout: Duration, ping_frames: bool) -> Self {
        if interval.is_zero() {
            Self::Off
        } else if ping_frames {
            Self::PingFrames { interval, timeout }
        } else {
            Self::Api { interval, timeout }
        }
    }

    /// After how many unanswered ping frames in a row the transport drops the connection: as many
    /// as intervals are needed to cover the timeout, at least one. `None` without ping frames.
    ///
    /// Both times count in whole seconds, and an interval below one second counts as one.
    #[must_use]
    pub fn missed_pongs(&self) -> Option<u32> {
        match *self {
            Self::PingFrames { interval, timeout } if !interval.is_zero() => {
                let missed = timeout.as_secs().div_ceil(interval.as_secs().max(1));
                Some(u32::try_from(missed.max(1)).unwrap_or(u32::MAX))
            }
            _ => None,
        }
    }
}

/// What a tick of the heartbeat found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Beat {
    /// It came before its time.
    NotDue,
    /// A ping is due.
    Due,
    /// The last answer is longer ago than the timeout.
    TimedOut,
}

/// The ping messages of one connection.
///
/// The next tick is one interval after the time at which the last one was handled, not after the
/// time it was due, and an answer is judged by the time of the tick. A clock that stands still
/// moves neither.
#[derive(Debug)]
pub(super) struct Pulse {
    interval: Duration,
    timeout: Duration,
    /// The last `pong`, or the opening.
    alive_at: Instant,
    /// `None` once the times of the clock are used up, or after a timeout.
    due: Option<Instant>,
}

impl Pulse {
    /// Starts with the opening of a connection. `None` if the core sends no ping messages.
    pub(super) fn start(heartbeat: Heartbeat, now: Instant) -> Option<Self> {
        match heartbeat {
            Heartbeat::Api { interval, timeout } if !interval.is_zero() => Some(Self {
                interval,
                timeout,
                alive_at: now,
                due: now.checked_add(interval),
            }),
            _ => None,
        }
    }

    /// A `pong` came.
    pub(super) fn answered(&mut self, now: Instant) {
        self.alive_at = now;
    }

    /// When the next tick is due.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.due
    }

    pub(super) fn tick(&mut self, now: Instant) -> Beat {
        if self.due.is_none_or(|due| now < due) {
            return Beat::NotDue;
        }
        if !self.timeout.is_zero() && now.saturating_duration_since(self.alive_at) > self.timeout {
            self.due = None;
            return Beat::TimedOut;
        }
        self.due = now.checked_add(self.interval);
        Beat::Due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(interval: u64, timeout: u64) -> Heartbeat {
        Heartbeat::new(
            Duration::from_secs(interval),
            Duration::from_secs(timeout),
            true,
        )
    }

    #[test]
    fn two_missed_pongs_cover_40_seconds_with_20_second_intervals() {
        assert_eq!(frames(20, 40).missed_pongs(), Some(2));
    }

    #[test]
    fn a_started_interval_counts_as_a_whole_one() {
        assert_eq!(frames(20, 41).missed_pongs(), Some(3));
        assert_eq!(frames(20, 20).missed_pongs(), Some(1));
    }

    #[test]
    fn a_timeout_below_the_interval_is_one_missed_pong() {
        assert_eq!(frames(20, 10).missed_pongs(), Some(1));
    }

    #[test]
    fn a_timeout_of_0_is_one_missed_pong() {
        assert_eq!(frames(20, 0).missed_pongs(), Some(1));
    }

    #[test]
    fn times_count_in_whole_seconds() {
        let heartbeat = Heartbeat::new(Duration::from_millis(500), Duration::from_secs(3), true);
        assert_eq!(heartbeat.missed_pongs(), Some(3));
        let heartbeat = Heartbeat::new(Duration::from_secs(1), Duration::from_millis(1900), true);
        assert_eq!(heartbeat.missed_pongs(), Some(1));
    }

    #[test]
    fn a_huge_timeout_does_not_overflow() {
        let heartbeat = Heartbeat::new(Duration::from_secs(1), Duration::MAX, true);
        assert_eq!(heartbeat.missed_pongs(), Some(u32::MAX));
    }

    #[test]
    fn an_interval_of_0_is_off_with_and_without_ping_frames() {
        let timeout = Duration::from_secs(40);
        assert_eq!(
            Heartbeat::new(Duration::ZERO, timeout, true),
            Heartbeat::Off
        );
        assert_eq!(
            Heartbeat::new(Duration::ZERO, timeout, false),
            Heartbeat::Off
        );
        let built_by_hand = Heartbeat::PingFrames {
            interval: Duration::ZERO,
            timeout,
        };
        assert_eq!(built_by_hand.missed_pongs(), None);
    }

    #[test]
    fn ping_messages_have_no_missed_pongs() {
        let api = Heartbeat::new(Duration::from_secs(20), Duration::from_secs(40), false);
        assert_eq!(api.missed_pongs(), None);
        assert_eq!(Heartbeat::Off.missed_pongs(), None);
    }

    #[test]
    fn an_interval_the_clock_cannot_hold_gives_no_tick() {
        let api = Heartbeat::Api {
            interval: Duration::MAX,
            timeout: Duration::from_secs(40),
        };
        let pulse = Pulse::start(api, Instant::now()).expect("ping messages");
        assert_eq!(pulse.deadline(), None);
    }
}
