//! WLED readiness, display ownership, and handoff decisions.

use crate::observe::Status;
use prysm_ports::{
    Error, Escalation, OpenIntent, OutputDisplay, OutputIssue, OutputObservation, Power, Readiness,
};
use std::net::IpAddr;

/// A successfully decoded WLED state reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WledObservation {
    pub(crate) power: Power,
    pub(crate) display: Display,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Display {
    Idle,
    Override,
    Ddp(Option<IpAddr>),
    OtherStream(Option<IpAddr>),
}

impl WledObservation {
    /// Decode the same `/json/si` reply used by the streaming observer.
    ///
    /// # Errors
    /// The payload is malformed or lacks the required WLED state fields.
    pub fn parse(body: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice::<Status>(body).map(|status| status.observation())
    }

    /// Report physical power and display facts without exposing WLED details.
    #[must_use]
    pub const fn output(self) -> OutputObservation {
        let display = match self.display {
            Display::Override => OutputDisplay::Override,
            Display::Ddp(_) => OutputDisplay::Live,
            Display::Idle | Display::OtherStream(_) => OutputDisplay::Idle,
        };
        OutputObservation {
            power: self.power,
            display,
        }
    }

    pub fn handoff(self, intent: OpenIntent) -> Option<OutputObservation> {
        let display = match (self.display, intent) {
            (Display::Override, OpenIntent::Resume | OpenIntent::IfIdle) => OutputDisplay::Override,
            (Display::Ddp(_) | Display::OtherStream(_), OpenIntent::IfIdle) => OutputDisplay::Live,
            _ => return None,
        };
        Some(OutputObservation {
            power: self.power,
            display,
        })
    }

    pub fn owns_stream(self, own_sender: Option<IpAddr>) -> bool {
        self.power == Power::On
            && matches!(self.display, Display::Ddp(Some(sender)) if Some(sender) == own_sender)
    }

    pub(crate) fn issue(self, own_sender: Option<IpAddr>) -> Option<OutputIssue> {
        if self.power == Power::Off {
            return Some(OutputIssue::Off);
        }
        match self.display {
            Display::Override => Some(OutputIssue::Overridden),
            Display::Idle => Some(OutputIssue::NotLive),
            Display::Ddp(sender) | Display::OtherStream(sender) => {
                (sender? != own_sender?).then_some(OutputIssue::OtherSender)
            }
        }
    }
}

/// Classify an adapter failure from its existing typed recovery decision.
/// Effects retired by their owner never deliver a failure here.
#[must_use]
pub fn readiness_failure(error: Error) -> Readiness<Error> {
    match error.escalation() {
        Escalation::Unanswered => Readiness::Waiting(error),
        Escalation::Ask(_) | Escalation::Restart => Readiness::Blocked(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prysm_ports::{AdapterLifecycle, Availability, Fix};
    use serde_json::json;

    const OURS: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    fn state(on: bool, lor: u8, lm: &str, lip: &str) -> WledObservation {
        let body = json!({
            "state": {"on": on, "lor": lor},
            "info": {"live": true, "lm": lm, "lip": lip},
        });
        WledObservation::parse(&serde_json::to_vec(&body).unwrap()).unwrap()
    }

    #[test]
    fn startup_reports_override_even_while_off_and_recognizes_only_ddp_as_live() {
        for lor in [1, 2] {
            assert_eq!(
                state(false, lor, "DDP", "").output(),
                OutputObservation {
                    power: Power::Off,
                    display: OutputDisplay::Override,
                },
            );
        }
        assert_eq!(
            state(true, 0, "DDP", "").output().display,
            OutputDisplay::Live
        );
        for mode in ["", "UDP"] {
            assert_eq!(
                state(true, 0, mode, "").output().display,
                OutputDisplay::Idle
            );
        }
        assert!(WledObservation::parse(br#"{"state":{"on":true}}"#).is_err());
    }

    #[test]
    fn streaming_display_distinguishes_override_external_and_idle() {
        for lor in [1, 2] {
            let seen = state(true, lor, "DDP", "");
            assert_eq!(seen.issue(Some(OURS)), Some(OutputIssue::Overridden));
        }

        let idle = state(true, 0, "", "");
        let external = state(true, 0, "DDP", "127.0.0.2");
        assert_eq!(external.issue(Some(OURS)), Some(OutputIssue::OtherSender));
        assert_eq!(idle.issue(Some(OURS)), Some(OutputIssue::NotLive));
    }

    #[test]
    fn a_live_stream_without_a_protocol_is_protected_on_wake() {
        let stream = WledObservation::parse(
            br#"{"state":{"on":true},"info":{"live":true,"lip":"127.0.0.1"}}"#,
        )
        .unwrap();
        assert_eq!(stream.output().display, OutputDisplay::Idle);
        assert_eq!(
            stream.handoff(OpenIntent::IfIdle).unwrap().display,
            OutputDisplay::Live
        );
        assert_eq!(stream.handoff(OpenIntent::Resume), None);
        assert!(!stream.owns_stream(Some(OURS)));
    }

    #[test]
    fn release_requires_control() {
        let ours = state(true, 0, "DDP", "127.0.0.1");
        let external = state(true, 0, "DDP", "127.0.0.2");
        let override_state = state(true, 2, "DDP", "127.0.0.1");
        assert!(ours.owns_stream(Some(OURS)));
        assert!(!ours.owns_stream(None));
        assert!(!external.owns_stream(Some(OURS)));
        assert!(!override_state.owns_stream(Some(OURS)));
    }

    #[test]
    fn unreachable_off_reports_waiting_after_local_release_and_monitor_can_recover() {
        let mut adapter = AdapterLifecycle::default();
        adapter.start(Readiness::Ready);
        let claim = adapter.claim().unwrap();
        let release = adapter.begin_release(&claim).unwrap();
        let unanswered = Error::other_escalating("WLED timed out", Escalation::Unanswered);
        adapter.observe(readiness_failure(unanswered));
        assert_eq!(adapter.released(&release), Some(Availability::Waiting));
        assert_eq!(adapter.availability(), Availability::Waiting);

        adapter.observe(Readiness::Ready);
        assert_eq!(adapter.availability(), Availability::Ready);

        let invalid =
            Error::other_escalating("unexpected reply", Escalation::Ask(Fix::ChangeSettings));
        adapter.observe(readiness_failure(invalid));
        assert_eq!(adapter.availability(), Availability::Blocked);
    }
}
