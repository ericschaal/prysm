//! Where the worker is, with what is valid only there.
use super::recovery::{After, WorkerStage, after};
use crate::state::{Asked, FullWorker, Problem, SlimWorker};
use prysm_webos_link::{Event, Failure, Fix, FullStatus, KILL_AFTER, SlimStatus, WorkerStatus};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Running(Run),
    Stopping(Stopping),
    /// No worker: the person is asked. Left only by their or the TV's
    /// action ([`super::Machine::dismiss`]).
    Asking(Problem),
    /// A worker let go after its kill may still exist and hold the capture:
    /// the person is asked to restart the TV. The next decision can change
    /// with intent, but it waits for [`super::Input::LetGoReaped`].
    LetGo(Then),
}

fn unreaped_worker() -> Problem {
    Problem {
        asked: Asked::Ask(Fix::RestartTv),
        message: format!(
            "worker not reaped {} s after its kill",
            KILL_AFTER.as_secs()
        ),
    }
}

impl Phase {
    pub(super) fn full_worker(&self) -> FullWorker {
        match self {
            Self::Idle => FullWorker::Stopped,
            Self::Running(run) => {
                let report = run.report.full();
                FullWorker::Running {
                    capturing: report.is_some_and(|report| report.capturing),
                    fps: report.and_then(|report| report.fps),
                    lights: report.and_then(|report| report.lights),
                    portal: report.and_then(|report| report.portal.clone()),
                    problem: run.problem(),
                }
            }
            Self::Stopping(stop) => FullWorker::Stopping {
                portal: stop.portal.clone(),
                problem: stop.problem(),
            },
            Self::Asking(problem) => FullWorker::Asking {
                problem: problem.clone(),
            },
            Self::LetGo(_) => FullWorker::Asking {
                problem: unreaped_worker(),
            },
        }
    }

    pub(super) fn slim_worker(&self) -> SlimWorker {
        match self {
            Self::Idle => SlimWorker::Stopped,
            Self::Running(run) => {
                let SlimStatus { capturing, link } = run.report.slim().cloned().unwrap_or_default();
                SlimWorker::Running { capturing, link }
            }
            Self::Stopping(stop) => SlimWorker::Stopping {
                problem: stop.problem(),
            },
            Self::Asking(problem) => SlimWorker::Asking {
                problem: problem.clone(),
            },
            Self::LetGo(_) => SlimWorker::Asking {
                problem: unreaped_worker(),
            },
        }
    }
}

/// A running worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Run {
    /// When it last sent a line.
    pub(super) heard: Instant,
    pub(super) report: Report,
    pub(super) stage: WorkerStage,
    /// Why it says its run ends ([`prysm_webos_link::Event::Failed`]): its
    /// exit follows.
    pub(super) ended: Option<Failure>,
}

pub(super) enum WorkerUpdate<'a> {
    NoAction,
    CurrentFull(&'a FullStatus),
    WrongPackage,
}

impl Run {
    /// Record the heartbeat and return the supervisor action for this event.
    pub(super) fn receive(&mut self, event: Event, now: Instant) -> WorkerUpdate<'_> {
        self.heard = now;
        if self.ended.is_some() {
            return WorkerUpdate::NoAction;
        }
        match (&mut self.report, event) {
            (_, Event::Initialized {}) => self.stage = WorkerStage::Stable,
            (_, Event::Failed(failure)) => self.ended = Some(failure),
            (Report::Slim(kept), Event::Status(WorkerStatus::Slim(slim))) => *kept = slim,
            (Report::Full { status, .. }, Event::Status(WorkerStatus::Full(full))) => {
                *status = Some(full);
                if let Some(current) = self.report.current_full() {
                    return WorkerUpdate::CurrentFull(current);
                }
            }
            (_, Event::Status(_)) => return WorkerUpdate::WrongPackage,
        }
        WorkerUpdate::NoAction
    }

    pub(super) fn standby_intent(&self) -> prysm_ports::Startup {
        use prysm_ports::{LightingTarget, Startup};
        let Some(status) = self.report.current_full() else {
            return Startup::ObserveOutput;
        };
        match status.target {
            LightingTarget::Off => Startup::StayOff,
            LightingTarget::ScreenSync if self.ended.is_none() && status.failure.is_none() => {
                Startup::ResumeScreenSync
            }
            _ => Startup::ObserveOutput,
        }
    }

    /// What it asks of the person while it runs: why its run ends, else
    /// its report's failure (full; a slim worker's are its link's own).
    pub(super) fn problem(&self) -> Option<Problem> {
        match self.reported_recovery()? {
            After::Restart(_) => None,
            After::GiveUp(problem) | After::Ask(problem) => Some(problem),
        }
    }

    pub(super) fn reported_recovery(&self) -> Option<After> {
        let failure = self
            .ended
            .as_ref()
            .or_else(|| self.report.current_full()?.failure.as_ref())?;
        Some(after(self.stage, failure.clone()))
    }
}

/// A worker being stopped: it was sent `sent`; at `at` the next step is due
/// (a kill, then letting go).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stopping {
    pub(super) at: Instant,
    pub(super) sent: Sent,
    pub(super) then: Then,
    /// Full: the portal address it last reported, until it was stopped and
    /// since (the portal answers until it exits).
    pub(super) portal: Option<String>,
}

impl Stopping {
    fn problem(&self) -> Option<Problem> {
        match &self.then {
            Then::Ask(problem) => Some(problem.clone()),
            Then::Idle | Then::Restart => None,
        }
    }
}

/// The last signal a stopping worker was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sent {
    Terminate,
    Kill,
}

/// What follows a stopping worker's exit. Decided once per worker: what it
/// reports while it stops changes nothing (a stop asked for ends its run,
/// and the next worker is a new process anyway). Only an action of the
/// person or the TV (`Idle`) and letting it go ([`Phase::LetGo`]) change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Then {
    /// The person or the TV asked for the stop: nothing, or at once a new
    /// worker if one is wanted (new worker settings).
    Idle,
    /// A new process at once, its restart spent.
    Restart,
    /// The person is asked.
    Ask(Problem),
}

/// What the current worker last reported, in its package's terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Report {
    Full {
        /// The `sequence` of the last [`prysm_webos_link::Command::Target`]
        /// sent to this worker; 0 before any (it started with the package's
        /// target). A report that applied an older one does not change the
        /// target back.
        sent: u64,
        status: Option<FullStatus>,
    },
    Slim(SlimStatus),
}

impl Report {
    /// The full report that has applied the last command sent to this worker.
    pub(super) fn current_full(&self) -> Option<&FullStatus> {
        match self {
            Self::Full {
                sent,
                status: Some(status),
            } if status.applied >= *sent => Some(status),
            _ => None,
        }
    }

    pub(super) fn full(&self) -> Option<&FullStatus> {
        match self {
            Self::Full { status, .. } => status.as_ref(),
            Self::Slim(_) => None,
        }
    }

    pub(super) fn slim(&self) -> Option<&SlimStatus> {
        match self {
            Self::Full { .. } => None,
            Self::Slim(status) => Some(status),
        }
    }
}
