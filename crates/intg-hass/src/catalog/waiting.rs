// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The requests of a Remote that wait until the entities are up to date.
//!
//! Without the component, the states of the used entities come with the subscription of the client:
//! its first states. A set of used entities that changes, and a subscription that is sent again, get
//! a revision from the client, and first states with that revision or a later one answer them. So
//! first states are on their way while the last ones that came are older than the last revision.

use ha_client::Revision;
use tokio::sync::oneshot;

/// A request of a Remote, and what it waits for.
#[derive(Debug)]
struct Request<R> {
    done: oneshot::Sender<()>,
    /// The first states it waits for: those of this revision, or of a later one.
    first: Option<R>,
    /// It waits for the list of entities that is asked for.
    list: bool,
}

/// Which first states are on their way, and the requests that wait.
///
/// The SDK makes one request of a kind at a time and gives it up after 5 seconds, so there are few.
/// One that is given up is dropped when the next one comes.
#[derive(Debug, Default)]
pub(super) struct Waiting<R = Revision> {
    /// The last revision the client has returned.
    asked: R,
    /// The revision of the last first states that were given. `None` before those of a connection.
    seen: Option<R>,
    requests: Vec<Request<R>>,
}

impl<R: Copy + Ord> Waiting<R> {
    /// The client has returned this revision for a set of used entities, or for a subscription that
    /// is sent again.
    pub(super) fn asked(&mut self, revision: R) {
        self.asked = self.asked.max(revision);
    }

    /// Whether first states are on their way.
    pub(super) fn is_pending(&self) -> bool {
        self.seen < Some(self.asked)
    }

    /// Whether these first states are of a set that was replaced since: those of a later revision
    /// follow.
    pub(super) fn is_older(&self, revision: R) -> bool {
        revision < self.asked
    }

    /// A request waits: for the first states that are on their way if `first`, and for the list that
    /// is asked for if `list`. It is told at once if there is nothing to wait for.
    pub(super) fn add(&mut self, done: oneshot::Sender<()>, first: bool, list: bool) {
        // Nobody waits any more for an answer that has not come in time.
        self.requests.retain(|request| !request.done.is_closed());
        let first = (first && self.is_pending()).then_some(self.asked);
        self.requests.push(Request { done, first, list });
        self.tell();
    }

    /// The first states of this revision are given.
    pub(super) fn came(&mut self, revision: R) {
        self.seen = self.seen.max(Some(revision));
        for request in &mut self.requests {
            request.first.take_if(|first| *first <= revision);
        }
        self.tell();
    }

    /// The list that was asked for is given.
    pub(super) fn listed(&mut self) {
        for request in &mut self.requests {
            request.list = false;
        }
        self.tell();
    }

    /// The component is found: no first states come any more. What waits for them waits for the list
    /// of the component.
    pub(super) fn component_found(&mut self) {
        for request in &mut self.requests {
            request.first = None;
            request.list = true;
        }
    }

    /// Tells the requests that wait for nothing any more.
    fn tell(&mut self) {
        let (told, waiting) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|request| request.first.is_none() && !request.list);
        self.requests = waiting;
        for request in told {
            // An error means that nobody waits any more.
            let _ = request.done.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::oneshot::error::TryRecvError;

    use super::*;

    type Answer = oneshot::Receiver<()>;

    /// A request that waits for these.
    fn add(waiting: &mut Waiting<u32>, first: bool, list: bool) -> Answer {
        let (done, answer) = oneshot::channel();
        waiting.add(done, first, list);
        answer
    }

    fn is_told(answer: &mut Answer) -> bool {
        match answer.try_recv() {
            Ok(()) => true,
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Closed) => panic!("the request was dropped"),
        }
    }

    #[test]
    fn the_first_states_of_a_connection_are_on_their_way_from_its_start() {
        let mut waiting = Waiting::<u32>::default();
        assert!(waiting.is_pending());
        let mut states = add(&mut waiting, true, false);
        assert!(!is_told(&mut states));
        waiting.came(0);
        assert!(!waiting.is_pending());
        assert!(is_told(&mut states));
    }

    #[test]
    fn a_request_that_nothing_is_on_its_way_for_is_told_at_once() {
        let mut waiting = Waiting::<u32>::default();
        waiting.came(0);
        assert!(is_told(&mut add(&mut waiting, true, false)));
        // The same set again: the client returns the revision of before.
        waiting.asked(0);
        assert!(is_told(&mut add(&mut waiting, true, false)));
    }

    #[test]
    fn a_request_waits_for_the_first_states_of_the_subscription_that_is_on_its_way() {
        let mut waiting = Waiting::<u32>::default();
        waiting.came(0);
        waiting.asked(1);
        assert!(waiting.is_pending());
        let mut states = add(&mut waiting, true, false);
        // First states that were on their way before the set changed.
        assert!(waiting.is_older(0));
        waiting.came(0);
        assert!(!is_told(&mut states));
        assert!(!waiting.is_older(1));
        waiting.came(1);
        assert!(is_told(&mut states));
        assert!(!waiting.is_pending());
    }

    #[test]
    fn a_newer_subscription_answers_what_waits_for_the_one_it_replaced() {
        let mut waiting = Waiting::<u32>::default();
        waiting.came(0);
        waiting.asked(1);
        let mut older = add(&mut waiting, true, false);
        waiting.asked(2);
        let mut newer = add(&mut waiting, true, false);
        // The client has ended the subscription of revision 1: its first states never come.
        waiting.came(2);
        assert!(is_told(&mut older));
        assert!(is_told(&mut newer));
    }

    #[test]
    fn older_first_states_answer_only_what_was_asked_before_them() {
        let mut waiting = Waiting::<u32>::default();
        waiting.came(0);
        waiting.asked(1);
        let mut older = add(&mut waiting, true, false);
        waiting.asked(2);
        let mut newer = add(&mut waiting, true, false);
        waiting.came(1);
        assert!(is_told(&mut older));
        assert!(!is_told(&mut newer));
        assert!(waiting.is_pending());
        // A revision that is returned late does not take back what has come.
        waiting.asked(1);
        waiting.came(2);
        assert!(is_told(&mut newer));
        assert!(!waiting.is_pending());
    }

    #[test]
    fn a_request_for_the_list_waits_for_the_list_and_for_the_first_states() {
        let mut waiting = Waiting::<u32>::default();
        let mut entities = add(&mut waiting, true, true);
        let mut states = add(&mut waiting, true, false);
        waiting.listed();
        assert!(!is_told(&mut entities));
        waiting.came(0);
        assert!(is_told(&mut entities));
        assert!(is_told(&mut states));

        let mut entities = add(&mut waiting, true, true);
        waiting.came(0);
        assert!(!is_told(&mut entities));
        waiting.listed();
        assert!(is_told(&mut entities));
    }

    #[test]
    fn with_the_component_a_request_waits_for_the_list_only() {
        let mut waiting = Waiting::<u32>::default();
        let mut states = add(&mut waiting, false, true);
        assert!(!is_told(&mut states));
        waiting.listed();
        assert!(is_told(&mut states));
    }

    #[test]
    fn when_the_component_is_found_what_waits_for_first_states_waits_for_its_list() {
        let mut waiting = Waiting::<u32>::default();
        waiting.came(0);
        waiting.asked(1);
        let mut states = add(&mut waiting, true, false);
        let mut entities = add(&mut waiting, true, true);
        waiting.component_found();
        assert!(!is_told(&mut states));
        assert!(!is_told(&mut entities));
        waiting.listed();
        assert!(is_told(&mut states));
        assert!(is_told(&mut entities));
    }

    #[test]
    fn a_request_that_was_given_up_is_dropped_with_the_next_one() {
        let mut waiting = Waiting::<u32>::default();
        drop(add(&mut waiting, true, false));
        let mut states = add(&mut waiting, true, false);
        assert_eq!(waiting.requests.len(), 1);
        waiting.came(0);
        assert!(is_told(&mut states));
        assert!(waiting.requests.is_empty());
    }
}
