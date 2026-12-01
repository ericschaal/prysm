//! One opened device. Its [`OwnerThread`] checks the settings against the
//! device's formats, then runs the blocking native capture
//! (`prysm_capture_device_sys::capture`), which publishes readiness and the newest frame
//! through a [`CaptureSink`]; the capture's result becomes the terminal
//! failure and the release result. The session thread only waits with a
//! deadline.
use prysm_capture_device_sys::{CAMERA_ACCESS_WAIT, CaptureError, CaptureSink};
use prysm_core::Frame;
use prysm_ports::{Error, Escalation, Hangup, OwnerThread, Result, Worker};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Deadlines {
    /// How long `open` waits for the format check and native activation
    /// together.
    pub ready: Duration,
    /// How long `close` waits for the capture to release the device. Shorter
    /// than the runtime's session stop deadline so the adapter reports first.
    /// V4L2 notices a stop within its poll timeout (1 s plus one frame
    /// period); `AVFoundation` at once.
    pub release: Duration,
}

impl Deadlines {
    pub(crate) const DEVICE: Self = Self {
        ready: Duration::from_secs(10),
        release: Duration::from_secs(3),
    };
}

/// What session start gets of the readiness deadline after macOS's camera
/// access request is answered at the last moment.
const START_AFTER_ACCESS: Duration = Duration::from_secs(3);
const _: () = assert!(
    CAMERA_ACCESS_WAIT
        .saturating_add(START_AFTER_ACCESS)
        .as_millis()
        <= Deadlines::DEVICE.ready.as_millis(),
    "the camera access wait leaves session start too little of the readiness deadline"
);

const _: () = assert!(
    Deadlines::DEVICE
        .ready
        .saturating_add(Deadlines::DEVICE.release)
        .as_millis()
        <= prysm_ports::SOURCE_OPEN_LIMIT.as_millis(),
    "a device open (readiness, then the release of a failed one) must fit the source open limit"
);

/// The owner thread as the native capture sees it.
struct Sink(Worker);

impl CaptureSink for Sink {
    fn ready(&self) {
        self.0.ready();
    }

    fn frame(&self, frame: Frame) {
        self.0.offer(frame);
    }

    fn should_stop(&self, wait: Duration) -> bool {
        self.0.sleep(wait);
        self.0.stopped()
    }

    fn wake(&self) {
        self.0.wakeup().wake();
    }
}

/// `error` under `context`, escalating as its cause says.
pub(crate) fn failure(context: &str, error: CaptureError) -> Error {
    let escalation = error.escalation();
    Error::adapter_escalating(context, error, escalation)
}

/// Wait for native readiness and close the worker if startup fails.
pub(super) fn start(
    deadlines: Deadlines,
    stop: &Hangup,
    check: impl FnOnce() -> Result<()> + Send + 'static,
    capture: impl FnOnce(&Arc<dyn CaptureSink>) -> Result<(), CaptureError> + Send + 'static,
) -> Result<OwnerThread> {
    let thread = OwnerThread::spawn(
        "prysm-capture-device",
        "video device capture thread",
        deadlines.release,
        move |worker| {
            if let Err(refused) = worker.watch("format query", check) {
                worker.fail(refused);
                return Ok(());
            }
            let sink: Arc<dyn CaptureSink> = Arc::new(Sink(worker.clone()));
            match capture(&sink) {
                Ok(()) => Ok(()),
                Err(error @ CaptureError::Cleanup(_)) => {
                    let error = failure("video device release is unconfirmed", error);
                    worker.fail(error.clone());
                    Err(error)
                }
                Err(error) => {
                    worker.fail(failure("video device capture failed", error));
                    Ok(())
                }
            }
        },
    )?;
    wait_ready(thread, deadlines.ready, stop)
}

fn wait_ready(thread: OwnerThread, ready: Duration, stop: &Hangup) -> Result<OwnerThread> {
    match thread.wait_ready_with_stop(ready, stop) {
        Ok(true) => Ok(thread),
        Ok(false) => {
            let late = format!("video device was not ready within {ready:?}");
            Err(match thread.close() {
                Ok(()) => Error::other(late),
                Err(unreleased) => Error::adapter_escalating(late, unreleased, Escalation::Restart),
            })
        }
        Err(failure) => match thread.close() {
            Ok(()) => Err(failure),
            Err(_) if failure.escalation() == Escalation::Restart => Err(failure),
            Err(unreleased) => Err(Error::adapter_escalating(
                format!("{failure}; video device release is unconfirmed"),
                unreleased,
                Escalation::Restart,
            )),
        },
    }
}
