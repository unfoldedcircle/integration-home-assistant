// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The life of a connection: its phases, the heartbeat, closing, and why it ended.
//!
//! [`Link`] is told what happened and returns what to do. It reads no message: whoever reads
//! them says what they meant.

mod heartbeat;

use std::time::Instant;

use crate::{ConnectError, EndReason, Loss, ProtocolError};
use heartbeat::{Beat, Pulse};

pub use heartbeat::Heartbeat;

/// Close code of a normal closure.
const NORMAL: u16 = 1000;
/// Close code for a kind of data the client does not take.
const UNSUPPORTED: u16 = 1003;
/// Close code for data that is not what its kind promises.
const INVALID: u16 = 1007;
/// The reason in the close frame after an unanswered heartbeat.
const HEARTBEAT_TIMEOUT: &str = "heartbeat timeout";

/// Where a connection is in its life. It only moves forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The attempt runs.
    Connecting,
    /// The WebSocket connection is there, the authentication is not done.
    Opened,
    /// Home Assistant accepted the access token.
    Authenticated,
    /// The client has its source of state changes.
    Usable,
    /// It is over, for good.
    Ended,
}

/// Why the transport says that an established connection is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    /// It was lost, or the server closed it.
    Lost(Loss),
    /// The ping frames of the transport stayed unanswered.
    KeepAlive,
    /// This side closed it.
    ClosedLocally,
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The transport established the connection.
    Opened,
    /// Home Assistant accepted the access token.
    Authenticated,
    /// The client has its source of state changes.
    Usable,
    /// Home Assistant rejected the access token.
    Rejected,
    /// Home Assistant answered a ping message.
    Pong,
    /// Home Assistant sent something the client cannot go on with, or the identifiers are used up.
    Fault(ProtocolError),
    /// The owner closes the client, or has dropped every handle of it.
    CloseRequested,
    /// The connection attempt failed.
    AttemptFailed(ConnectError),
    /// The transport reports the end of the connection.
    Ended(Gone),
    /// The time of [`Link::deadline`] has come.
    Tick,
}

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// Send a ping message. One that cannot be queued counts as sent.
    SendPing,
    /// Close the connection with this close frame.
    Close {
        /// The close code.
        code: u16,
        /// The reason of the close frame. Empty for none.
        reason: &'static str,
    },
    /// The connection reached this phase: [`Phase::Opened`], [`Phase::Authenticated`] or
    /// [`Phase::Usable`], each at most once.
    Report(Phase),
    /// The connection ended: stop the transport. Returned once; nothing follows, ever.
    End(EndReason),
}

/// The life of one connection, from the attempt to its end.
///
/// It ends in the call that finds the cause: it does not wait for the transport to confirm a
/// close. After the end every input is ignored, so a late event of the transport or a second
/// cause changes neither the reason nor anything else.
#[derive(Debug)]
pub struct Link {
    phase: Phase,
    heartbeat: Heartbeat,
    /// The ping messages, on an open connection that is watched with them.
    pulse: Option<Pulse>,
    /// A ping was due before the authentication and was not sent.
    ping_withheld: bool,
}

impl Link {
    /// A connection whose attempt is about to start.
    #[must_use]
    pub fn new(heartbeat: Heartbeat) -> Self {
        Self {
            phase: Phase::Connecting,
            heartbeat,
            pulse: None,
            ping_withheld: false,
        }
    }

    /// The phase the connection is in.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// When [`Input::Tick`] is wanted next. `None` without ping messages, before the opening and
    /// after the end.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.pulse.as_ref().and_then(Pulse::deadline)
    }

    /// Takes what happened at the time `now` and returns what to do, in this order.
    ///
    /// An input that does not fit the phase is ignored, with three exceptions that end the
    /// connection in every phase: a rejected token, a fault, and the end reported by the
    /// transport.
    pub fn handle(&mut self, input: Input, now: Instant) -> Vec<Output> {
        if self.phase == Phase::Ended {
            return Vec::new();
        }
        match input {
            Input::Opened => {
                if self.phase != Phase::Connecting {
                    return Vec::new();
                }
                // The timeout of the heartbeat counts from here, also before the authentication.
                self.pulse = Pulse::start(self.heartbeat, now);
                self.advance(Phase::Connecting, Phase::Opened)
            }
            Input::Authenticated => {
                // Nobody could answer a ping that was not sent: without this, a slow
                // authentication would end a healthy connection at the next tick.
                if self.phase == Phase::Opened
                    && self.ping_withheld
                    && let Some(pulse) = &mut self.pulse
                {
                    pulse.answered(now);
                }
                self.advance(Phase::Opened, Phase::Authenticated)
            }
            Input::Usable => self.advance(Phase::Authenticated, Phase::Usable),
            // No matter when: going on with a token Home Assistant rejected gets the client banned.
            Input::Rejected => self.end(Some((NORMAL, "")), EndReason::Unauthorized),
            Input::Pong => {
                if let Some(pulse) = &mut self.pulse {
                    pulse.answered(now);
                }
                Vec::new()
            }
            Input::Fault(fault) => {
                self.end(Some((close_code(fault), "")), EndReason::Protocol(fault))
            }
            Input::CloseRequested => self.end(Some((NORMAL, "")), EndReason::Closed),
            Input::AttemptFailed(error) => {
                if self.phase == Phase::Connecting {
                    self.end(None, EndReason::Unreachable(error))
                } else {
                    // There is one attempt, and it succeeded.
                    Vec::new()
                }
            }
            Input::Ended(gone) => {
                let reason = match gone {
                    Gone::Lost(loss) => EndReason::Lost(loss),
                    Gone::KeepAlive => EndReason::HeartbeatTimeout,
                    // The core did not ask for it, or the connection had ended already. So it
                    // was the owner.
                    Gone::ClosedLocally => EndReason::Closed,
                };
                self.end(None, reason)
            }
            Input::Tick => self.tick(now),
        }
    }

    fn advance(&mut self, from: Phase, to: Phase) -> Vec<Output> {
        if self.phase != from {
            return Vec::new();
        }
        self.phase = to;
        vec![Output::Report(to)]
    }

    fn tick(&mut self, now: Instant) -> Vec<Output> {
        let Some(pulse) = &mut self.pulse else {
            return Vec::new();
        };
        match pulse.tick(now) {
            Beat::NotDue => Vec::new(),
            Beat::TimedOut => self.end(
                Some((NORMAL, HEARTBEAT_TIMEOUT)),
                EndReason::HeartbeatTimeout,
            ),
            // Before the authentication Home Assistant takes nothing but `auth`: it could answer
            // a ping with a rejection, and a good token would count as rejected.
            Beat::Due if matches!(self.phase, Phase::Authenticated | Phase::Usable) => {
                vec![Output::SendPing]
            }
            Beat::Due => {
                self.ping_withheld = true;
                Vec::new()
            }
        }
    }

    /// Ends the connection, with a close frame if one is given and a connection is there.
    fn end(&mut self, close: Option<(u16, &'static str)>, reason: EndReason) -> Vec<Output> {
        let mut outputs = Vec::with_capacity(2);
        if let Some((code, reason)) = close
            && self.phase != Phase::Connecting
        {
            outputs.push(Output::Close { code, reason });
        }
        self.phase = Phase::Ended;
        self.pulse = None;
        outputs.push(Output::End(reason));
        outputs
    }
}

/// The close code the client sends when it gives up for this reason.
fn close_code(fault: ProtocolError) -> u16 {
    match fault {
        ProtocolError::Binary => UNSUPPORTED,
        ProtocolError::NotJson
        | ProtocolError::SubscriptionRefused
        | ProtocolError::StatesRefused => INVALID,
        // Nothing Home Assistant sent was wrong.
        ProtocolError::IdentifiersUsedUp => NORMAL,
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Duration;

    use super::*;

    const INTERVAL: Duration = Duration::from_secs(20);
    const TIMEOUT: Duration = Duration::from_secs(40);
    const OPEN_PHASES: [Phase; 3] = [Phase::Opened, Phase::Authenticated, Phase::Usable];

    fn api() -> Heartbeat {
        Heartbeat::new(INTERVAL, TIMEOUT, false)
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// A link that reached `phase` at the time `t0`.
    fn link_in(phase: Phase, heartbeat: Heartbeat, t0: Instant) -> Link {
        let mut link = Link::new(heartbeat);
        let path: &[Input] = match phase {
            Phase::Connecting => &[],
            Phase::Opened => &[Input::Opened],
            Phase::Authenticated => &[Input::Opened, Input::Authenticated],
            Phase::Usable => &[Input::Opened, Input::Authenticated, Input::Usable],
            Phase::Ended => &[Input::CloseRequested],
        };
        for input in path {
            link.handle(input.clone(), t0);
        }
        assert_eq!(link.phase(), phase);
        link
    }

    fn ended(close: Option<(u16, &'static str)>, reason: EndReason) -> Vec<Output> {
        let mut outputs = Vec::new();
        if let Some((code, reason)) = close {
            outputs.push(Output::Close { code, reason });
        }
        outputs.push(Output::End(reason));
        outputs
    }

    fn refused() -> ConnectError {
        ConnectError::Io {
            kind: io::ErrorKind::ConnectionRefused,
            message: "connection refused".into(),
        }
    }

    fn every_input() -> Vec<Input> {
        vec![
            Input::Opened,
            Input::Authenticated,
            Input::Usable,
            Input::Rejected,
            Input::Pong,
            Input::Fault(ProtocolError::NotJson),
            Input::Fault(ProtocolError::Binary),
            Input::Fault(ProtocolError::SubscriptionRefused),
            Input::Fault(ProtocolError::StatesRefused),
            Input::Fault(ProtocolError::IdentifiersUsedUp),
            Input::CloseRequested,
            Input::AttemptFailed(ConnectError::Timeout),
            Input::Ended(Gone::Lost(Loss::StreamEnded)),
            Input::Ended(Gone::KeepAlive),
            Input::Ended(Gone::ClosedLocally),
            Input::Tick,
        ]
    }

    // The phases

    #[test]
    fn a_connection_goes_through_its_phases_and_reports_each_once() {
        let now = Instant::now();
        let mut link = Link::new(api());
        assert_eq!(link.phase(), Phase::Connecting);

        for (input, phase) in [
            (Input::Opened, Phase::Opened),
            (Input::Authenticated, Phase::Authenticated),
            (Input::Usable, Phase::Usable),
        ] {
            assert_eq!(link.handle(input.clone(), now), vec![Output::Report(phase)]);
            assert_eq!(link.phase(), phase);
            assert_eq!(link.handle(input, now), vec![], "reported twice");
        }
    }

    #[test]
    fn a_phase_is_not_skipped() {
        let now = Instant::now();

        let mut link = Link::new(api());
        assert_eq!(link.handle(Input::Authenticated, now), vec![]);
        assert_eq!(link.handle(Input::Usable, now), vec![]);
        assert_eq!(link.phase(), Phase::Connecting);

        let mut link = link_in(Phase::Opened, api(), now);
        assert_eq!(link.handle(Input::Usable, now), vec![]);
        assert_eq!(link.phase(), Phase::Opened);
    }

    // Why a connection ends

    #[test]
    fn a_failed_attempt_ends_as_unreachable_with_its_cause() {
        for error in [
            ConnectError::Timeout,
            ConnectError::Tls("unknown issuer".into()),
            ConnectError::Http(404),
            refused(),
            ConnectError::Other("no WebSocket server".into()),
        ] {
            let mut link = Link::new(api());
            assert_eq!(
                link.handle(Input::AttemptFailed(error.clone()), Instant::now()),
                ended(None, EndReason::Unreachable(error))
            );
        }
    }

    #[test]
    fn a_rejected_token_closes_with_1000_and_ends_as_unauthorized() {
        for phase in OPEN_PHASES {
            let now = Instant::now();
            let mut link = link_in(phase, api(), now);
            assert_eq!(
                link.handle(Input::Rejected, now),
                ended(Some((1000, "")), EndReason::Unauthorized),
                "{phase:?}"
            );
        }
    }

    #[test]
    fn a_text_that_is_no_json_object_closes_with_1007() {
        assert_fault_closes_with(ProtocolError::NotJson, 1007);
    }

    #[test]
    fn a_binary_message_closes_with_1003() {
        assert_fault_closes_with(ProtocolError::Binary, 1003);
    }

    #[test]
    fn a_refused_subscription_to_state_changes_closes_with_1007() {
        assert_fault_closes_with(ProtocolError::SubscriptionRefused, 1007);
    }

    #[test]
    fn a_refused_states_request_closes_with_1007() {
        assert_fault_closes_with(ProtocolError::StatesRefused, 1007);
    }

    #[test]
    fn used_up_identifiers_close_with_1000() {
        assert_fault_closes_with(ProtocolError::IdentifiersUsedUp, 1000);
    }

    fn assert_fault_closes_with(fault: ProtocolError, code: u16) {
        for phase in OPEN_PHASES {
            let now = Instant::now();
            let mut link = link_in(phase, api(), now);
            assert_eq!(
                link.handle(Input::Fault(fault), now),
                ended(Some((code, "")), EndReason::Protocol(fault)),
                "{phase:?}"
            );
        }
    }

    #[test]
    fn a_connection_the_client_did_not_close_ends_as_lost() {
        for loss in [
            Loss::ByServer {
                code: Some(1001),
                reason: "going away".into(),
            },
            Loss::ByServer {
                code: None,
                reason: String::new(),
            },
            Loss::StreamEnded,
            Loss::Failed("message too long".into()),
        ] {
            for phase in OPEN_PHASES {
                let now = Instant::now();
                let mut link = link_in(phase, api(), now);
                assert_eq!(
                    link.handle(Input::Ended(Gone::Lost(loss.clone())), now),
                    ended(None, EndReason::Lost(loss.clone())),
                    "{phase:?}"
                );
            }
        }
    }

    #[test]
    fn unanswered_ping_frames_end_as_heartbeat_timeout_without_a_close_frame() {
        let now = Instant::now();
        let frames = Heartbeat::new(INTERVAL, TIMEOUT, true);
        let mut link = link_in(Phase::Usable, frames, now);
        assert_eq!(
            link.handle(Input::Ended(Gone::KeepAlive), now),
            ended(None, EndReason::HeartbeatTimeout)
        );
    }

    #[test]
    fn a_close_of_this_side_the_core_did_not_ask_for_ends_as_closed() {
        let now = Instant::now();
        let mut link = link_in(Phase::Usable, api(), now);
        assert_eq!(
            link.handle(Input::Ended(Gone::ClosedLocally), now),
            ended(None, EndReason::Closed)
        );
    }

    #[test]
    fn a_close_request_on_a_connection_closes_with_1000_and_ends_as_closed() {
        for phase in OPEN_PHASES {
            let now = Instant::now();
            let mut link = link_in(phase, api(), now);
            assert_eq!(
                link.handle(Input::CloseRequested, now),
                ended(Some((1000, "")), EndReason::Closed),
                "{phase:?}"
            );
        }
    }

    #[test]
    fn a_close_request_while_connecting_ends_without_a_close_frame() {
        let mut link = Link::new(api());
        assert_eq!(
            link.handle(Input::CloseRequested, Instant::now()),
            ended(None, EndReason::Closed)
        );
    }

    #[test]
    fn a_close_request_after_the_end_does_nothing() {
        let now = Instant::now();
        let mut link = link_in(Phase::Ended, api(), now);
        assert_eq!(link.handle(Input::CloseRequested, now), vec![]);
    }

    // What does not end it

    #[test]
    fn what_cannot_happen_before_the_opening_is_ignored() {
        let now = Instant::now();
        let mut link = Link::new(api());
        for input in [Input::Pong, Input::Tick] {
            assert_eq!(link.handle(input, now + secs(3600)), vec![]);
        }
        assert_eq!(link.phase(), Phase::Connecting);
        assert_eq!(link.deadline(), None);
    }

    #[test]
    fn a_rejection_or_a_fault_before_the_opening_ends_without_a_close_frame() {
        let now = Instant::now();
        assert_eq!(
            Link::new(api()).handle(Input::Rejected, now),
            ended(None, EndReason::Unauthorized)
        );
        assert_eq!(
            Link::new(api()).handle(Input::Fault(ProtocolError::Binary), now),
            ended(None, EndReason::Protocol(ProtocolError::Binary))
        );
    }

    #[test]
    fn a_failed_attempt_on_an_open_connection_is_ignored() {
        for phase in OPEN_PHASES {
            let now = Instant::now();
            let mut link = link_in(phase, api(), now);
            assert_eq!(link.handle(Input::AttemptFailed(refused()), now), vec![]);
            assert_eq!(link.phase(), phase);
        }
    }

    // The end is reported once

    #[test]
    fn a_late_event_of_the_transport_after_the_end_is_ignored() {
        let now = Instant::now();
        let mut link = link_in(Phase::Usable, api(), now);
        link.handle(Input::Fault(ProtocolError::NotJson), now);

        // The transport confirms the close of the client, and what it had read before follows.
        for input in [
            Input::Ended(Gone::ClosedLocally),
            Input::Pong,
            Input::Rejected,
            Input::Tick,
        ] {
            assert_eq!(link.handle(input, now + secs(60)), vec![]);
        }
    }

    #[test]
    fn a_close_request_during_a_close_by_the_client_keeps_the_first_reason() {
        let now = Instant::now();
        let mut link = link_in(Phase::Usable, api(), now);
        assert_eq!(
            link.handle(Input::Rejected, now),
            ended(Some((1000, "")), EndReason::Unauthorized)
        );
        assert_eq!(link.handle(Input::CloseRequested, now), vec![]);
    }

    #[test]
    fn a_loss_right_after_the_own_close_frame_is_not_a_second_end() {
        let now = Instant::now();
        let mut link = link_in(Phase::Usable, api(), now);
        assert_eq!(
            link.handle(Input::CloseRequested, now),
            ended(Some((1000, "")), EndReason::Closed)
        );
        let reset = Gone::Lost(Loss::Failed("connection reset".into()));
        assert_eq!(link.handle(Input::Ended(reset), now), vec![]);
    }

    #[test]
    fn a_failed_attempt_after_a_close_request_is_not_a_second_end() {
        let now = Instant::now();
        let mut link = Link::new(api());
        assert_eq!(
            link.handle(Input::CloseRequested, now),
            ended(None, EndReason::Closed)
        );
        let cancelled = ConnectError::Other("cancelled".into());
        assert_eq!(link.handle(Input::AttemptFailed(cancelled), now), vec![]);
    }

    /// Every order of three inputs from every phase, with ping messages, ping frames and without
    /// a heartbeat.
    #[test]
    fn every_input_in_every_phase_ends_at_most_once_and_does_nothing_after() {
        let t0 = Instant::now();
        let phases = [
            Phase::Connecting,
            Phase::Opened,
            Phase::Authenticated,
            Phase::Usable,
            Phase::Ended,
        ];
        let heartbeats = [
            api(),
            Heartbeat::new(INTERVAL, TIMEOUT, true),
            Heartbeat::Off,
        ];
        let inputs = every_input();

        for heartbeat in heartbeats {
            for phase in phases {
                for first in &inputs {
                    for second in &inputs {
                        for third in &inputs {
                            let sequence = [first, second, third];
                            let mut link = link_in(phase, heartbeat, t0);
                            let mut outputs = Vec::new();
                            // 25 seconds apart: every tick is due, and the second one is too
                            // late for a pong that never came.
                            for (step, input) in (1u32..).zip(sequence) {
                                outputs.extend(link.handle(input.clone(), t0 + secs(25) * step));
                            }
                            assert_one_end(&link, &outputs, phase, &sequence);
                        }
                    }
                }
            }
        }
    }

    fn assert_one_end(link: &Link, outputs: &[Output], start: Phase, sequence: &[&Input]) {
        let context = format!("from {start:?}: {sequence:?} gave {outputs:?}");
        let ends = outputs
            .iter()
            .filter(|output| matches!(output, Output::End(_)))
            .count();
        let closes = outputs
            .iter()
            .filter(|output| matches!(output, Output::Close { .. }))
            .count();

        if start == Phase::Ended {
            assert!(outputs.is_empty(), "{context}");
        }
        assert!(ends <= 1, "{context}");
        assert!(closes <= ends, "{context}");
        assert_eq!(
            link.phase() == Phase::Ended,
            ends == 1 || start == Phase::Ended,
            "{context}"
        );
        if let Some(end) = outputs
            .iter()
            .position(|output| matches!(output, Output::End(_)))
        {
            assert_eq!(end + 1, outputs.len(), "{context}");
            if closes == 1 {
                assert!(
                    matches!(outputs[end - 1], Output::Close { .. }),
                    "{context}"
                );
            }
        }
        if link.phase() == Phase::Ended {
            assert_eq!(link.deadline(), None, "{context}");
        }
    }

    // The heartbeat with ping messages

    #[test]
    fn answered_pings_are_sent_every_interval_and_keep_the_connection() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);

        for n in 1..=10 {
            let due = t0 + INTERVAL * n;
            assert_eq!(link.deadline(), Some(due));
            assert_eq!(link.handle(Input::Tick, due), vec![Output::SendPing]);
            assert_eq!(link.handle(Input::Pong, due + ms(10)), vec![]);
        }
        assert_eq!(link.phase(), Phase::Usable);
    }

    #[test]
    fn unanswered_pings_end_it_when_one_is_due_after_the_timeout() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(20)),
            vec![Output::SendPing]
        );
        // The last answer.
        link.handle(Input::Pong, t0 + ms(20_010));

        assert_eq!(
            link.handle(Input::Tick, t0 + secs(40)),
            vec![Output::SendPing]
        );
        // 39.99 seconds after the last answer: not yet.
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(60)),
            vec![Output::SendPing]
        );
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(80)),
            ended(
                Some((1000, "heartbeat timeout")),
                EndReason::HeartbeatTimeout
            )
        );
        assert_eq!(link.deadline(), None);
    }

    #[test]
    fn an_answer_exactly_the_timeout_ago_is_not_too_old() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        link.handle(Input::Tick, t0 + secs(20));

        assert_eq!(
            link.handle(Input::Tick, t0 + secs(40)),
            vec![Output::SendPing]
        );
        assert_eq!(
            link.handle(Input::Tick, t0 + ms(60_000)),
            ended(
                Some((1000, "heartbeat timeout")),
                EndReason::HeartbeatTimeout
            )
        );
    }

    #[test]
    fn only_a_pong_counts_as_an_answer() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Opened, api(), t0);
        // Much happens, but no pong comes.
        link.handle(Input::Authenticated, t0 + secs(1));
        link.handle(Input::Usable, t0 + secs(2));
        link.handle(Input::Tick, t0 + secs(20));
        link.handle(Input::Tick, t0 + secs(40));

        assert_eq!(
            link.handle(Input::Tick, t0 + secs(60)),
            ended(
                Some((1000, "heartbeat timeout")),
                EndReason::HeartbeatTimeout
            )
        );
    }

    #[test]
    fn a_timeout_of_0_never_ends_the_connection() {
        let t0 = Instant::now();
        let heartbeat = Heartbeat::new(INTERVAL, Duration::ZERO, false);
        let mut link = link_in(Phase::Usable, heartbeat, t0);

        for n in 1..=200 {
            assert_eq!(
                link.handle(Input::Tick, t0 + INTERVAL * n),
                vec![Output::SendPing]
            );
        }
        assert_eq!(link.phase(), Phase::Usable);
    }

    #[test]
    fn an_interval_of_0_gives_no_tick_and_no_ping() {
        let t0 = Instant::now();
        let by_hand = Heartbeat::Api {
            interval: Duration::ZERO,
            timeout: TIMEOUT,
        };
        for heartbeat in [Heartbeat::new(Duration::ZERO, TIMEOUT, false), by_hand] {
            let mut link = link_in(Phase::Usable, heartbeat, t0);
            assert_eq!(link.deadline(), None);
            assert_eq!(link.handle(Input::Tick, t0 + secs(3600)), vec![]);
            assert_eq!(link.phase(), Phase::Usable);
        }
    }

    #[test]
    fn ping_frames_give_no_tick_and_no_ping_message() {
        let t0 = Instant::now();
        let frames = Heartbeat::new(INTERVAL, TIMEOUT, true);
        let mut link = link_in(Phase::Usable, frames, t0);
        assert_eq!(link.deadline(), None);
        assert_eq!(link.handle(Input::Tick, t0 + secs(3600)), vec![]);
        assert_eq!(link.phase(), Phase::Usable);
    }

    #[test]
    fn no_ping_is_sent_before_the_authentication() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Opened, api(), t0);
        assert_eq!(link.deadline(), Some(t0 + secs(20)));
        assert_eq!(link.handle(Input::Tick, t0 + secs(20)), vec![]);
        assert_eq!(link.deadline(), Some(t0 + secs(40)));

        link.handle(Input::Authenticated, t0 + secs(21));
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(40)),
            vec![Output::SendPing]
        );
    }

    #[test]
    fn a_slow_authentication_does_not_end_a_healthy_connection() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Opened, api(), t0);
        link.handle(Input::Tick, t0 + secs(20));
        link.handle(Input::Authenticated, t0 + secs(25));
        // The opening is longer ago than the timeout, but no ping could be answered yet.
        assert_eq!(
            link.handle(Input::Tick, t0 + ms(40_001)),
            vec![Output::SendPing]
        );
    }

    #[test]
    fn a_silent_peer_is_ended_as_soon_as_ever_after_a_normal_authentication() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Opened, api(), t0);
        link.handle(Input::Authenticated, t0 + ms(100));
        link.handle(Input::Tick, t0 + secs(20));
        assert_eq!(
            link.handle(Input::Tick, t0 + ms(40_001)),
            ended(
                Some((1000, "heartbeat timeout")),
                EndReason::HeartbeatTimeout
            )
        );
    }

    #[test]
    fn a_peer_that_is_silent_after_the_opening_is_ended_after_the_timeout() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Opened, api(), t0);
        assert_eq!(link.handle(Input::Tick, t0 + secs(20)), vec![]);
        assert_eq!(link.handle(Input::Tick, t0 + secs(40)), vec![]);
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(60)),
            ended(
                Some((1000, "heartbeat timeout")),
                EndReason::HeartbeatTimeout
            )
        );
    }

    #[test]
    fn a_tick_before_its_time_does_nothing() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        assert_eq!(link.handle(Input::Tick, t0 + ms(19_999)), vec![]);
        assert_eq!(link.deadline(), Some(t0 + secs(20)));
    }

    #[test]
    fn the_next_ping_is_one_interval_after_a_late_tick() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(23)),
            vec![Output::SendPing]
        );
        assert_eq!(link.deadline(), Some(t0 + secs(43)));
    }

    /// The clock of a suspended system stands still, and so do the timers of the layer. Nothing
    /// is due while it stands, and afterwards the heartbeat goes on where it was.
    #[test]
    fn a_clock_that_stood_still_for_an_hour_does_not_end_a_healthy_connection() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(20)),
            vec![Output::SendPing]
        );
        link.handle(Input::Pong, t0 + ms(20_010));

        // An hour of suspend, 10 seconds after the ping: the clock does not move. Whatever
        // wakes the layer meanwhile finds nothing to do.
        let asleep = t0 + secs(30);
        for _ in 0..3600 {
            assert_eq!(link.handle(Input::Tick, asleep), vec![]);
        }
        assert_eq!(link.deadline(), Some(t0 + secs(40)));

        // Awake: the clock goes on from where it stood.
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(40)),
            vec![Output::SendPing]
        );
        link.handle(Input::Pong, t0 + ms(40_010));
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(60)),
            vec![Output::SendPing]
        );
        assert_eq!(link.phase(), Phase::Usable);
    }

    /// The ping before the suspend is answered after it, or not at all: the answer has the rest
    /// of the timeout on the clock that stood still, as today.
    #[test]
    fn a_suspend_between_a_ping_and_its_pong_leaves_the_pong_its_time() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0);
        link.handle(Input::Tick, t0 + secs(20));
        link.handle(Input::Pong, t0 + ms(20_010));
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(40)),
            vec![Output::SendPing]
        );

        // Suspended right after the ping. The pong comes with the wake-up, at the same time of
        // the clock.
        assert_eq!(link.handle(Input::Tick, t0 + secs(40)), vec![]);
        link.handle(Input::Pong, t0 + ms(40_001));
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(60)),
            vec![Output::SendPing]
        );
    }

    #[test]
    fn a_clock_that_goes_back_does_not_panic() {
        let t0 = Instant::now();
        let mut link = link_in(Phase::Usable, api(), t0 + secs(100));
        link.handle(Input::Pong, t0 + secs(130));
        assert_eq!(link.handle(Input::Tick, t0), vec![]);
        assert_eq!(
            link.handle(Input::Tick, t0 + secs(120)),
            vec![Output::SendPing]
        );
    }
}
