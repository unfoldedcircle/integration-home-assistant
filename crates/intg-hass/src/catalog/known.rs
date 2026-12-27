// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! What is read from Home Assistant before states are converted, kept from one connection to the next.
//!
//! A connection that follows a standby converts the first states with what the connection before has
//! read, and does not wait for it again.

use std::sync::{Arc, Mutex, PoisonError};

use url::Url;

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

/// The Home Assistant something was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Origin {
    /// The number of the settings of the user. A setup makes new ones.
    pub(crate) settings: u64,
    /// The address in effect, which the Remote can provide.
    pub(crate) url: Url,
}

/// What was read last, and from where. It is in the connector: a connection ends, and so does a series
/// of attempts with each standby.
#[derive(Debug, Default)]
pub(crate) struct Kept(Mutex<Option<(Origin, Known)>>);

impl Kept {
    /// What was read from this Home Assistant. `None` if nothing was: what was read with other
    /// settings is dropped.
    pub(crate) fn of(&self, origin: &Origin) -> Option<Known> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.take_if(|(read_from, _)| read_from != origin);
        kept.as_ref().map(|(_, known)| known.clone())
    }

    /// Keeps what a connection to this Home Assistant has read, also if it has read nothing: the
    /// next one does not wait for it again.
    pub(crate) fn keep(&self, origin: &Origin, known: &Known) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *kept = Some((origin.clone(), known.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::tests::display;

    fn origin(settings: u64, url: &str) -> Origin {
        Origin {
            settings,
            url: Url::parse(url).expect("an address"),
        }
    }

    fn read() -> Known {
        Known {
            display: Arc::new(display()),
            pipelines: Pipelines::default(),
        }
    }

    #[test]
    fn nothing_is_known_before_something_was_read() {
        let kept = Kept::default();
        assert!(
            kept.of(&origin(1, "ws://ha.local:8123/api/websocket"))
                .is_none()
        );
    }

    #[test]
    fn what_was_read_is_there_for_the_next_connection_with_the_same_settings() {
        let kept = Kept::default();
        let home = origin(1, "ws://ha.local:8123/api/websocket");
        kept.keep(&home, &read());
        for _ in 0..2 {
            let known = kept.of(&home).expect("what was read");
            assert_eq!(*known.display, display());
        }
    }

    #[test]
    fn a_connection_that_has_read_nothing_is_not_waited_for_again() {
        let kept = Kept::default();
        let home = origin(1, "ws://ha.local:8123/api/websocket");
        kept.keep(&home, &Known::default());
        let known = kept.of(&home).expect("what was read");
        assert_eq!(*known.display, Display::default());
    }

    #[test]
    fn other_settings_or_another_address_drop_what_was_read() {
        let home = origin(1, "ws://ha.local:8123/api/websocket");
        for other in [
            origin(2, "ws://ha.local:8123/api/websocket"),
            origin(1, "ws://other.local:8123/api/websocket"),
        ] {
            let kept = Kept::default();
            kept.keep(&home, &read());
            assert!(kept.of(&other).is_none());
            // Also for the settings of before: they were read from another Home Assistant since.
            assert!(kept.of(&home).is_none());
        }
    }
}
