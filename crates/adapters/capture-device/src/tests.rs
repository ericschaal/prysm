use super::*;
use crate::source::Deadlines;
use prysm_capture_device_sys::{CaptureError, CaptureSink};
use prysm_core::{Frame, PixelFormat};
use prysm_ports::{
    AdapterSettings, Error, Escalation, Fix, OwnerThread, Pull, Registry, Settings, chain,
};
use prysm_testkit::{eventually, within};
use std::error::Error as _;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

type CaptureResult = Result<(), CaptureError>;
type Capture = Box<dyn FnOnce(&Arc<dyn CaptureSink>) -> CaptureResult + Send>;
type Check = Box<dyn FnOnce() -> Result<()> + Send>;

fn start_worker(check: Check, capture: Capture, deadlines: Deadlines) -> Result<OwnerThread> {
    source::start(deadlines, &Hangup::default(), check, capture)
}

const LIMIT: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(50);
const TEST: Deadlines = Deadlines {
    ready: LIMIT,
    release: LIMIT,
};

fn frame(value: u8) -> Frame {
    Frame::fill(value, 8, 4, PixelFormat::RGB24).unwrap()
}

/// The native capture's side of the seam: the test drives its sink and
/// decides how it returns. Dropping it ends capture cleanly.
struct Native {
    sink: Arc<Mutex<Option<Arc<dyn CaptureSink>>>>,
    exit: mpsc::Sender<CaptureResult>,
}

impl Native {
    fn sink(&self) -> Arc<dyn CaptureSink> {
        eventually("the capture's sink", LIMIT, || {
            self.sink.lock().unwrap().clone()
        })
    }

    fn ready(&self) {
        self.sink().ready();
    }

    fn frame(&self, value: u8) {
        self.sink().frame(frame(value));
    }

    fn stop_requested(&self) -> bool {
        self.sink().should_stop(Duration::ZERO)
    }

    fn wait_stopped(&self) {
        eventually("the stop request", LIMIT, || {
            self.stop_requested().then_some(())
        });
    }

    /// Capture returns `result`.
    fn exit(&self, result: CaptureResult) {
        self.exit.send(result).unwrap();
    }

    fn released(&self) {
        self.exit(Ok(()));
    }
}

fn native() -> (Capture, Native) {
    let sink = Arc::new(Mutex::new(None));
    let (exit, exited) = mpsc::channel();
    let capture: Capture = Box::new({
        let sink = sink.clone();
        move |given: &Arc<dyn CaptureSink>| {
            *sink.lock().unwrap() = Some(given.clone());
            exited.recv().unwrap_or(Ok(()))
        }
    });
    (capture, Native { sink, exit })
}

fn disconnected() -> CaptureError {
    CaptureError::Disconnected {
        details: "cable unplugged".into(),
        source: None,
    }
}

/// A format check the settings pass.
fn admitted() -> Check {
    Box::new(|| Ok(()))
}

fn start(capture: Capture, deadlines: Deadlines) -> mpsc::Receiver<Result<OwnerThread>> {
    start_checked(admitted(), capture, deadlines)
}

fn start_checked(
    check: Check,
    capture: Capture,
    deadlines: Deadlines,
) -> mpsc::Receiver<Result<OwnerThread>> {
    let (done, started) = mpsc::channel();
    thread::spawn(move || {
        let _ = done.send(start_worker(check, capture, deadlines));
    });
    started
}

/// An opened source plus the native capture driving it.
fn opened() -> (OwnerThread, Native) {
    let (capture, native) = native();
    let started = start(capture, TEST);
    native.ready();
    (started.recv_timeout(LIMIT).unwrap().unwrap(), native)
}

fn close(frames: OwnerThread) -> mpsc::Receiver<Result<()>> {
    let (done, closed) = mpsc::channel();
    thread::spawn(move || {
        let _ = done.send(Box::new(frames).close());
    });
    closed
}

/// Close, let the capture stop, and expect certified release.
fn closes_cleanly(frames: OwnerThread, native: &Native) {
    let closed = close(frames);
    native.wait_stopped();
    native.released();
    closed.recv_timeout(LIMIT).unwrap().unwrap();
}

#[test]
fn open_waits_for_readiness_not_frames() {
    let (capture, native) = native();
    let opened = start(capture, TEST);
    assert!(opened.recv_timeout(SHORT).is_err(), "open returned early");
    native.ready();
    let mut frames = opened.recv_timeout(LIMIT).unwrap().unwrap();
    assert!(matches!(
        frames.next_frame(Duration::ZERO).unwrap(),
        Pull::Quiet
    ));
    closes_cleanly(frames, &native);
}

#[test]
fn cancellation_during_open_waits_for_device_release() {
    let (capture, native) = native();
    let stop = Hangup::default();
    let opening = {
        let stop = stop.clone();
        thread::spawn(move || source::start(TEST, &stop, admitted(), capture))
    };
    native.sink();
    stop.cut();
    native.wait_stopped();
    assert!(!opening.is_finished());
    native.released();
    let failure = opening.join().unwrap().unwrap_err();
    assert!(failure.cause::<prysm_ports::Stopping>().is_some());
}

#[test]
fn open_failure_reports_the_native_cause_after_release() {
    let (capture, native) = native();
    let opening = start(capture, TEST);
    native.exit(Err(disconnected()));
    let Err(error) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must fail");
    };
    assert_eq!(
        chain(&error),
        "video device capture failed: capture device disconnected: cable unplugged"
    );
    assert_eq!(error.escalation(), Escalation::FAIL_FAST);
}

#[test]
fn a_missing_device_fails_open_naming_it() {
    let (capture, native) = native();
    let opening = start(capture, TEST);
    native.exit(Err(CaptureError::DeviceNotFound {
        device: Some("/dev/video0".into()),
        source: Some(std::io::Error::from_raw_os_error(2)),
    }));
    let Err(error) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must fail");
    };
    assert_eq!(
        chain(&error),
        "video device capture failed: no video capture device at /dev/video0: \
         No such file or directory (os error 2)"
    );
    assert_eq!(error.escalation(), Escalation::Ask(Fix::ChangeSettings));
}

/// A refused camera permission fails open as an adapter failure saying what to do.
#[test]
fn refused_camera_access_fails_open_with_guidance() {
    let (capture, native) = native();
    let opening = start(capture, TEST);
    native.exit(Err(CaptureError::NoCameraAccess(
        prysm_capture_device_sys::CameraAccess::Denied,
    )));
    let Err(error @ Error::Adapter { .. }) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must fail as an adapter failure");
    };
    assert_eq!(
        chain(&error),
        "video device capture failed: camera access is not granted: allow the app that \
         starts Prysm (such as Terminal) under System Settings > Privacy & Security > \
         Camera, then restart that app"
    );
    assert_eq!(error.escalation(), Escalation::Ask(Fix::SetUp));
}

#[test]
fn open_timeout_stops_and_releases() {
    let (capture, native) = native();
    let deadlines = Deadlines {
        ready: SHORT,
        release: LIMIT,
    };
    let opening = start(capture, deadlines);
    native.wait_stopped();
    native.released();
    let Err(error) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must time out");
    };
    assert!(error.to_string().contains("not ready within"), "{error}");
    assert!(error.source().is_none(), "release was certified");
}

#[test]
fn open_timeout_reports_unconfirmed_release() {
    let (capture, native) = native();
    let deadlines = Deadlines {
        ready: SHORT,
        release: SHORT,
    };
    let Err(error) = within(LIMIT, move || start_worker(admitted(), capture, deadlines)) else {
        panic!("open must time out");
    };
    assert!(native.stop_requested());
    let text = chain(&error);
    assert!(text.contains("not ready within"), "{text}");
    assert!(text.contains("release is unconfirmed"), "{text}");
    assert_eq!(error.escalation(), Escalation::Restart);
}

#[test]
fn open_timeout_with_a_failed_release_asks_for_a_restart() {
    let (capture, native) = native();
    let deadlines = Deadlines {
        ready: SHORT,
        release: LIMIT,
    };
    let opening = start(capture, deadlines);
    native.wait_stopped();
    native.exit(Err(CaptureError::Cleanup(anyhow::anyhow!(
        "buffer release failed"
    ))));
    let Err(error) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must time out");
    };
    assert!(chain(&error).contains("release is unconfirmed"), "{error}");
    assert_eq!(error.escalation(), Escalation::Restart);
}

#[test]
fn a_refused_format_check_fails_open_before_capture_starts() {
    let (capture, native) = native();
    let check: Check = Box::new(|| Err(ValidationError::new("width", "not delivered").into()));
    let opening = start_checked(check, capture, TEST);
    let Err(Error::Invalid(refused)) = opening.recv_timeout(LIMIT).unwrap() else {
        panic!("open must refuse the settings");
    };
    assert_eq!(refused.field, "width");
    assert!(native.sink.lock().unwrap().is_none(), "capture started");
}

#[test]
fn a_format_check_that_never_returns_is_bounded_by_the_ready_wait() {
    let (capture, native) = native();
    let (_answer, never) = mpsc::channel::<()>();
    let check: Check = Box::new(move || {
        let _ = never.recv();
        Ok(())
    });
    let deadlines = Deadlines {
        ready: SHORT,
        release: SHORT,
    };
    let Err(error) = within(LIMIT, move || start_worker(check, capture, deadlines)) else {
        panic!("open must time out");
    };
    let text = chain(&error);
    assert!(text.contains("not ready within"), "{text}");
    assert!(text.contains("native format query has run"), "{text}");
    assert!(native.sink.lock().unwrap().is_none(), "capture started");
}

#[test]
fn newest_frame_wins() {
    let (capture, native) = native();
    let opening = start(capture, TEST);
    for value in 0..100 {
        native.frame(value);
    }
    native.ready();
    let mut frames = opening.recv_timeout(LIMIT).unwrap().unwrap();
    assert_eq!(
        frames
            .next_frame(LIMIT)
            .unwrap()
            .into_frame()
            .unwrap()
            .as_slice(),
        &[99; 96]
    );
    assert!(matches!(
        frames.next_frame(Duration::ZERO).unwrap(),
        Pull::Quiet
    ));

    native.frame(1);
    assert_eq!(frames.peek().unwrap().as_slice(), &[1; 96]);
    native.frame(2);
    let source: &mut dyn FrameSource = &mut frames;
    let newest = source.next_frame(LIMIT).unwrap().into_frame().unwrap();
    assert_eq!(newest.as_slice(), &[2; 96]);
    assert!(matches!(
        frames.next_frame(Duration::ZERO).unwrap(),
        Pull::Quiet
    ));

    closes_cleanly(frames, &native);
}

#[test]
fn timeout_returns_none() {
    let (mut frames, native) = opened();
    let started = Instant::now();
    assert!(matches!(frames.next_frame(SHORT).unwrap(), Pull::Quiet));
    assert!(started.elapsed() >= SHORT);
    closes_cleanly(frames, &native);
}

#[test]
fn native_failure_propagates_and_release_is_still_certified() {
    let (mut frames, native) = opened();
    native.frame(1);
    native.exit(Err(disconnected()));
    native.wait_stopped();
    let error = frames.next_frame(Duration::ZERO).unwrap_err();
    assert_eq!(
        chain(&error),
        "video device capture failed: capture device disconnected: cable unplugged"
    );
    assert!(
        frames.next_frame(Duration::ZERO).is_err(),
        "failure is sticky"
    );
    close(frames).recv_timeout(LIMIT).unwrap().unwrap();
}

/// A device gone while capturing (V4L2's ENODEV) has nothing left to release:
/// a capture failure with its cause, not an unconfirmed release.
#[test]
fn a_lost_device_is_a_capture_failure_with_a_certified_release() {
    let (mut frames, native) = opened();
    native.exit(Err(CaptureError::Disconnected {
        details: "error capturing frame".into(),
        source: Some(std::io::Error::other("No such device")),
    }));
    let error = frames.next_frame(LIMIT).unwrap_err();
    assert_eq!(
        chain(&error),
        "video device capture failed: capture device disconnected: error capturing frame: No such device"
    );
    let mut cause = error.source();
    while let Some(inner) = cause
        && !inner.is::<std::io::Error>()
    {
        cause = inner.source();
    }
    assert!(cause.is_some(), "the I/O cause is kept");
    close(frames).recv_timeout(LIMIT).unwrap().unwrap();
}

#[test]
fn unexpected_clean_exit_is_a_failure() {
    let (mut frames, native) = opened();
    native.released();
    let error = frames.next_frame(LIMIT).unwrap_err();
    assert!(error.to_string().contains("ended unexpectedly"), "{error}");
    close(frames).recv_timeout(LIMIT).unwrap().unwrap();
}

#[test]
fn close_waits_for_and_certifies_release() {
    let (frames, native) = opened();
    let closed = close(frames);
    native.wait_stopped();
    assert!(
        closed.recv_timeout(SHORT).is_err(),
        "close returned before release"
    );
    native.released();
    closed.recv_timeout(LIMIT).unwrap().unwrap();
}

#[test]
fn close_reports_failed_release() {
    let (frames, native) = opened();
    let closed = close(frames);
    native.wait_stopped();
    native.exit(Err(CaptureError::Cleanup(anyhow::anyhow!(
        "buffer release failed"
    ))));
    let error = closed.recv_timeout(LIMIT).unwrap().unwrap_err();
    assert_eq!(
        chain(&error),
        "video device release is unconfirmed: native capture cleanup failed: buffer release failed: buffer release failed"
    );
    assert_eq!(error.escalation(), Escalation::Restart);
}

#[test]
fn close_reports_a_capture_that_does_not_stop() {
    let (capture, native) = native();
    let deadlines = Deadlines {
        ready: LIMIT,
        release: SHORT,
    };
    let opening = start(capture, deadlines);
    native.ready();
    let frames = opening.recv_timeout(LIMIT).unwrap().unwrap();
    let error = close(frames).recv_timeout(LIMIT).unwrap().unwrap_err();
    assert!(native.stop_requested());
    assert!(
        error
            .to_string()
            .contains("video device capture thread did not stop"),
        "{error}"
    );
}

#[test]
fn drop_without_close_stops_and_waits() {
    let (frames, native) = opened();
    let (done, dropped) = mpsc::channel();
    thread::spawn(move || {
        drop(frames);
        let _ = done.send(());
    });
    native.wait_stopped();
    native.released();
    dropped.recv_timeout(LIMIT).unwrap();
}

#[test]
fn settings_file_shape_and_defaults() {
    let settings: Settings =
        serde_json::from_str(r#"{ "capture": { "kind": "device", "device": "/dev/video0" } }"#)
            .unwrap();
    let mut registry = Registry::default();
    registry.add_source(DeviceSource);
    registry.validate(&settings).unwrap();

    let typed: DeviceSettings =
        serde_json::from_value(serde_json::to_value(settings.capture.unwrap().fields).unwrap())
            .unwrap();
    assert_eq!(typed, DeviceSettings::new("/dev/video0"));
    assert_eq!((typed.width, typed.height, typed.fps), (640, 360, 30));

    let encoded = AdapterSettings::new(DeviceSource::KIND, &typed);
    assert_eq!(
        serde_json::to_value(&encoded).unwrap(),
        serde_json::json!({ "kind": "device", "device": "/dev/video0", "width": 640, "height": 360, "fps": 30 })
    );
}

#[test]
fn settings_validation_names_the_field() {
    let field = |change: fn(&mut DeviceSettings)| {
        let mut settings = DeviceSettings::new("/dev/video0");
        change(&mut settings);
        DeviceSource.validate(&settings).unwrap_err().field
    };
    assert_eq!(field(|s| s.device = " ".into()), "device");
    assert_eq!(field(|s| s.device = "a\0b".into()), "device");
    assert_eq!(field(|s| s.width = 0), "width");
    assert_eq!(field(|s| s.width = 3841), "width");
    assert_eq!(field(|s| s.height = 0), "height");
    assert_eq!(field(|s| s.height = 2161), "height");
    assert_eq!(field(|s| s.fps = 0), "fps");

    let mut registry = Registry::default();
    registry.add_source(DeviceSource);
    let unknown: Settings = serde_json::from_str(
        r#"{ "capture": { "kind": "device", "device": "/dev/video0", "rate": 30 } }"#,
    )
    .unwrap();
    assert!(matches!(
        registry.validate(&unknown),
        Err(Error::Decode { .. })
    ));
}

#[test]
fn real_backend_missing_device_fails_without_hanging() {
    let settings = DeviceSettings::new("/dev/prysm-test-missing-device");
    // A backend that does not fail at once is bounded by the adapter's own
    // deadlines: waiting for activation, then for release.
    let Deadlines { ready, release } = Deadlines::DEVICE;
    let Err(error) = within(ready + release + LIMIT, move || {
        DeviceSource.open(&settings)
    }) else {
        panic!("a missing device must not open");
    };
    assert!(!chain(&error).is_empty());
}

/// Whatever this machine has (often nothing): each found device fills a
/// `device` that validates, and listing opens nothing. The platform's own
/// enumeration can take seconds (macOS with a Continuity camera).
#[test]
fn candidates_fill_a_valid_device() {
    let found = within(Duration::from_secs(30), || {
        let mut registry = Registry::default();
        registry.add_source(DeviceSource);
        registry.candidates(prysm_ports::Section::Capture, "device")
    })
    .unwrap();
    for candidate in found {
        let settings: DeviceSettings =
            serde_json::from_value(candidate.fields.clone().into()).unwrap();
        assert_eq!(settings.validate(), Ok(()), "{candidate:?}");
        assert_eq!(candidate.detail.as_deref(), Some(settings.device.as_str()));
        assert!(
            matches!(DeviceSource.modes(&settings), Modes::Known { .. }),
            "{candidate:?}"
        );
        let odd = DeviceSettings {
            width: 3,
            ..settings
        };
        let Err(Error::Invalid(invalid)) = DeviceSource.open(&odd) else {
            panic!("3 pixels wide opened");
        };
        assert_eq!(invalid.field, "width");
    }
    assert_eq!(
        DeviceSource.modes(&DeviceSettings::new("/dev/prysm-test-missing-device")),
        Modes::Unknown
    );
}
