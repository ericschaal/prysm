//! The Prysm runtime: concurrency lives here, adapters are plain blocking objects.
//!
//! - [`Engine`]: one Tokio task and the only mailbox; settings, target, session.
//! - `Session`: one thread owning source, processor and output.
//! - [`Counters`]: totals the sessions keep for an opt-in `/metrics`.
//! - [`Forwarder`]: the session loop for capture-only hosts.
//! - [`Prysm`]: the builder hosts list their adapters and surfaces on.
//! - `logging` (feature `logging`): where the hosts' `tracing` lines go.
mod builder;
mod engine;
mod feeds;
mod forwarder;
mod intent;
mod meter;
mod null;
mod session;
mod session_lifecycle;
mod slot;
mod stats;
mod surface;
mod worker;

#[cfg(feature = "testkit")]
pub mod fakes;
#[cfg(feature = "logging")]
pub mod logging;

pub use builder::{Builder, COMMAND_LIMIT, Prysm, STOP_DEADLINE};
pub use engine::{CALIBRATION_TIMEOUT, Engine, EngineHandle, TRIAL_TIMEOUT};
pub use feeds::{ColorsWatch, Preview, PreviewWatch, Watch};
pub use forwarder::Forwarder;
pub use null::{NullOutput, NullSettings};
pub use prysm_ports::Startup;
pub use prysm_processor::{SampleError, sample_rgb};
pub use stats::{Counters, Timing};
pub use surface::{Shutdown, Surface};
pub use worker::TICK;
