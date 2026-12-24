// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What a user can enter for the settings of a connection: the ranges of the fields of the setup, which
//! are the limits for the entered and for the stored values as well.

use std::ops::RangeInclusive;

/// In seconds.
pub const CONNECTION_TIMEOUT: RangeInclusive<u8> = 3..=30;
/// In seconds.
pub const REQUEST_TIMEOUT: RangeInclusive<u8> = 3..=30;
/// In units of 1024 bytes.
pub const MAX_FRAME_SIZE_KB: RangeInclusive<u64> = 1024..=16384;
/// The first delay in milliseconds.
pub const RECONNECT_FIRST_MS: RangeInclusive<u64> = 100..=600_000;
/// The longest delay in milliseconds.
pub const RECONNECT_LONGEST_MS: RangeInclusive<u64> = 1000..=600_000;
/// By which each delay is longer than the one before.
pub const RECONNECT_FACTOR: RangeInclusive<f32> = 1.0..=10.0;
/// In seconds. 0 as well, which turns the heartbeat off.
pub const HEARTBEAT_INTERVAL: RangeInclusive<u64> = 5..=60;
/// In seconds.
pub const HEARTBEAT_TIMEOUT: RangeInclusive<u64> = 6..=300;
