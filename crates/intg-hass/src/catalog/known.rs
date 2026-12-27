// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What is read from Home Assistant before states are converted, kept from one connection to the next.
//!
//! A connection that follows a standby converts the first states with what the connection before has
//! read, and does not wait for it again.

use std::sync::{Arc, Mutex, PoisonError};

use crate::display::Display;
use crate::voice::Pipelines;

/// What the entities are converted with.
#[derive(Debug, Clone, Default)]
pub(crate) struct Known {
    /// How the sensors are displayed.
    pub(crate) display: Arc<Display>,
    /// The Assist pipelines, which the voice assistant has as profiles.
    pub(crate) pipelines: Pipelines,
}

/// What was read last. It is in the connector: a connection ends, and so does a series of attempts
/// with each standby.
#[derive(Debug, Default)]
pub(crate) struct Kept(Mutex<Option<Known>>);

impl Kept {
    /// What the last connection has read. `None` if none has read so far.
    pub(crate) fn last(&self) -> Option<Known> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.clone()
    }

    /// Keeps what a connection has read, also if it could read nothing: the next one does not wait
    /// for it again.
    pub(crate) fn keep(&self, known: &Known) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *kept = Some(known.clone());
    }
}
