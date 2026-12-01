//! Whether WLED is showing Prysm's colours, from its own state, how much its
//! own brightness dims them, how many LEDs it drives, and the gamma it
//! applies to them.
//!
//! One request [`EVERY`] after the last one ended, whatever it answered: a
//! check that fails blocks nothing, and the next one sees a device that
//! answers again. `GET /json/si`, except that the second check and every
//! [`CONFIG_EVERY`]th after it read `GET /json/cfg` instead. The caller's
//! thread never waits for WLED: the connect, the request and the reply each
//! go as far as they can without blocking at every poll, and the check is
//! abandoned [`REPLY`] after it started. Nothing is sent to change WLED's
//! state: Prysm reports, keeps sending, and the LEDs follow again once WLED
//! takes the colours.
//!
//! WLED shows realtime (DDP) colours at its master brightness `bri` scaled by
//! the LED preferences' brightness factor (`light.scale-bri`, percent,
//! capped at full), unless the realtime setting "Force max brightness"
//! (`if.live.maxbri`) is on: then at full brightness times that factor.
//! With "Use Gamma correction for brightness" on (`light.gc.bri`, reported
//! as 1 when off) it first passes the brightness through its gamma table
//! (`setBrightness`: `gamma8`, then `scaledBri`).
//!
//! It raises realtime colours to its colour gamma (`light.gc.col`, reported
//! as 1 when off) unless "Disable realtime gamma correction"
//! (`if.live.no-gc`) is on: then they are linear.
//!
//! Its LED count is the state check's `info.leds.count`: WLED's total
//! length, at no extra request.
//!
//! Without a configuration read (none yet, or WLED refuses it behind its
//! settings PIN) no brightness is reported and the gamma is unknown.
use crate::classify::{self, Cause};
use crate::ddp::{Gamma, Transfer, route_address};
use crate::http::{self, RequestError};
use crate::lifecycle::{Display, WledObservation};
use prysm_ports::{DeviceBrightness, DeviceReport, OutputIssue, Power, chain};
use serde::Deserialize;
use socket2::{Domain, Protocol, Socket, Type};
use std::io::{self, ErrorKind, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

/// How long after a check ends the next starts, whatever it answered.
pub const EVERY: Duration = Duration::from_secs(1);
/// How long a check may take, from the connect to the end of the reply;
/// nothing waits for it meanwhile.
pub(crate) const REPLY: Duration = Duration::from_secs(1);
/// Every this many checks one reads the configuration instead of the state
/// (the second check, then about every 30 s): what scales realtime colours
/// changes only when someone saves WLED's settings, so a change is reported
/// within half a minute at no extra request.
const CONFIG_EVERY: u32 = 30;
/// WLED's brightness scale: `bri` is 0–255.
const FULL: NonZeroU32 = NonZeroU32::new(255).unwrap();

/// What a check asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    State,
    Config,
}

pub struct Observer {
    device: SocketAddr,
    ddp: SocketAddr,
    host: String,
    every: Duration,
    next: Instant,
    /// Checks started; picks which ask the next one is.
    checks: u32,
    /// `None`: only state checks.
    config_every: Option<u32>,
    pending: Option<Pending>,
    issue: Option<OutputIssue>,
    observation: Option<WledObservation>,
    /// The local address only when HTTP and DDP agree on the route.
    known_sender: Option<IpAddr>,
    /// `bri` from the latest state that answered, kept through checks that
    /// got no answer: colours are encoded for it meanwhile.
    bri: Option<u8>,
    /// `info.leds.count` from the latest state that answered; `None` after
    /// one that did not.
    leds: Option<u32>,
    /// What scales realtime colours, from the latest configuration read.
    config: Option<Realtime>,
}

/// A check in flight: connecting, then sending its request, then reading
/// the reply, each as far as it goes without blocking.
struct Pending {
    ask: Ask,
    stream: TcpStream,
    /// This host's address on the connection to WLED, once connected.
    local: Option<IpAddr>,
    /// What is left of the request to send once connected.
    unsent: Vec<u8>,
    reply: Vec<u8>,
    deadline: Instant,
}

impl Observer {
    /// The first check is `every` after `now`, once colours have reached WLED.
    pub fn new(
        device: SocketAddr,
        ddp: SocketAddr,
        host: &str,
        every: Duration,
        now: Instant,
    ) -> Self {
        Self {
            device,
            ddp,
            host: host.to_owned(),
            every,
            next: now + every,
            checks: 0,
            config_every: Some(CONFIG_EVERY),
            pending: None,
            issue: None,
            observation: None,
            known_sender: None,
            bri: None,
            leds: None,
            config: None,
        }
    }

    /// Only state checks, for tests that script every reply.
    #[cfg(test)]
    pub fn state_only(mut self) -> Self {
        self.config_every = None;
        self
    }

    /// The device's own brightness while it scales Prysm's colours, from
    /// the latest state and configuration; `None` until both answered and
    /// while the latest state check got no answer.
    pub fn brightness(&self) -> Option<DeviceBrightness> {
        if self.issue == Some(OutputIssue::Unreachable) {
            return None;
        }
        self.level()
            .map(|level| DeviceBrightness::of(level.into(), FULL))
    }

    /// [`Self::poll`], with the brightness and LED count known then.
    pub fn report(&mut self, now: Instant) -> DeviceReport {
        DeviceReport {
            issue: self.poll(now),
            brightness: self.brightness(),
            led_count: self.led_count(),
        }
    }

    /// The brightness WLED scales Prysm's colours by, 0–255 (its
    /// `scaledBri`), as [`Observer::brightness`] knows it.
    pub fn level(&self) -> Option<u8> {
        let config = self.config?;
        let bri = if config.force_max { u8::MAX } else { self.bri? };
        let bri = config.brightness_gamma.correct(bri);
        let level = u32::from(bri) * u32::from(config.scale) / 100;
        Some(u8::try_from(level).unwrap_or(u8::MAX))
    }

    pub(crate) const fn observation(&self) -> Option<WledObservation> {
        self.observation
    }

    pub(crate) const fn known_sender(&self) -> Option<IpAddr> {
        self.known_sender
    }

    /// How many LEDs WLED drives, from the latest state; `None` until one
    /// answered and after one that did not.
    pub fn led_count(&self) -> Option<u32> {
        self.leds
    }

    /// How to encode colours for the gamma WLED applies, from the latest
    /// configuration read; sRGB until one gave the gamma.
    pub fn transfer(&self) -> Transfer {
        self.config
            .and_then(|config| config.gamma)
            .map_or(Transfer::Srgb, Transfer::Gamma)
    }

    /// Advance the check to `now` without waiting for WLED: send the one
    /// due, or read the reply in flight; the latest finding.
    pub fn poll(&mut self, now: Instant) -> Option<OutputIssue> {
        if self.pending.is_none() && now >= self.next {
            let ask = self.ask();
            self.checks = self.checks.wrapping_add(1);
            match self.send(now, ask) {
                Ok(pending) => self.pending = Some(pending),
                Err(error) => self.answered(now, ask, Err(error)),
            }
        }
        if let Some(pending) = &mut self.pending {
            let answer = match pending.advance() {
                Ok(None) if now < pending.deadline => return self.issue,
                Ok(None) => Err(io::Error::from(ErrorKind::TimedOut).into()),
                Ok(Some(answer)) => Ok(answer),
                Err(error) => Err(error),
            };
            let ask = pending.ask;
            self.pending = None;
            self.answered(now, ask, answer);
        }
        self.issue
    }

    /// The second check, then every [`CONFIG_EVERY`]th, reads the
    /// configuration; the rest read the state.
    fn ask(&self) -> Ask {
        match self.config_every {
            Some(every) if self.checks % every == 1 % every => Ask::Config,
            _ => Ask::State,
        }
    }

    fn answered(&mut self, now: Instant, ask: Ask, body: Result<(Vec<u8>, IpAddr), RequestError>) {
        match ask {
            Ask::State => self.finish(
                now,
                body.and_then(|(body, local)| Ok((serde_json::from_slice(&body)?, local))),
            ),
            Ask::Config => self.configured(
                now,
                body.and_then(|(body, _)| Ok(serde_json::from_slice::<Config>(&body)?)),
            ),
        }
    }

    /// Records a configuration read. A failure (WLED's settings PIN refuses
    /// it, say) keeps what an earlier read found and does not touch the
    /// state check's finding; its cause is logged at debug level.
    fn configured(&mut self, now: Instant, answer: Result<Config, RequestError>) {
        self.next = now + self.every;
        match answer {
            Ok(config) => self.config = Some(config.into()),
            Err(error) => tracing::debug!(
                device = %self.device,
                error = %chain(&error),
                "WLED configuration read got no usable answer"
            ),
        }
    }

    /// Abandon a check in flight, so the device's next request is ours alone.
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    #[cfg(test)]
    pub fn checking(&self) -> bool {
        self.pending.is_some()
    }

    /// Start a check with a connect that does not wait for the device.
    fn send(&self, now: Instant, ask: Ask) -> Result<Pending, RequestError> {
        let path = match ask {
            Ask::State => "/json/si",
            Ask::Config => "/json/cfg",
        };
        let socket = Socket::new(
            Domain::for_address(self.device),
            Type::STREAM,
            Some(Protocol::TCP),
        )
        .and_then(|socket| socket.set_nonblocking(true).map(|()| socket))
        .map_err(|error| RequestError::Connect(error.into()))?;
        match socket.connect(&self.device.into()) {
            Ok(()) => {}
            Err(error) if connecting(&error) => {}
            Err(error) => return Err(RequestError::Connect(error.into())),
        }
        Ok(Pending {
            ask,
            stream: socket.into(),
            local: None,
            unsent: http::get(path, &self.host).into_bytes(),
            reply: Vec::new(),
            deadline: now + REPLY,
        })
    }

    /// Records a check's outcome. Any failure, a reply that is not WLED's
    /// state included, reports [`OutputIssue::Unreachable`]: the check only
    /// reports, and no other issue says it. Its cause and what it would
    /// escalate as ([`classify::escalation`]) are logged at debug level.
    fn finish(&mut self, now: Instant, answer: Result<(Status, IpAddr), RequestError>) {
        self.next = now + self.every;
        let status = answer.as_ref().ok().map(|(status, _)| status);
        if let Some(status) = status {
            self.bri = status.state.bri;
        }
        self.leds = status
            .and_then(|status| status.info.leds)
            .map(|leds| leds.count);
        self.issue = match answer {
            Ok((status, local)) => {
                self.known_sender =
                    route_address(self.ddp).filter(|ddp| *ddp == local.to_canonical());
                let observed = status.observation();
                self.observation = Some(observed);
                observed.issue(self.known_sender)
            }
            Err(error) => {
                self.observation = None;
                self.known_sender = None;
                tracing::debug!(
                    device = %self.device,
                    error = %chain(&error),
                    escalation = ?classify::escalation(Cause::Request(&error)),
                    "WLED state check got no usable answer"
                );
                Some(OutputIssue::Unreachable)
            }
        };
    }
}

/// A non-blocking connect that goes on: `EINPROGRESS` on Unix,
/// `WSAEWOULDBLOCK` on Windows.
fn connecting(error: &io::Error) -> bool {
    #[cfg(unix)]
    let in_progress = error.raw_os_error() == Some(libc::EINPROGRESS);
    #[cfg(not(unix))]
    let in_progress = false;
    in_progress || error.kind() == ErrorKind::WouldBlock
}

impl Pending {
    /// Go as far as the socket lets without waiting: finish the connect,
    /// send the request, read the reply. The body, with this host's address
    /// on the connection, once the whole reply arrived; `None` while more is
    /// to come.
    fn advance(&mut self) -> Result<Option<(Vec<u8>, IpAddr)>, RequestError> {
        let local = match self.local {
            Some(local) => local,
            None => {
                // A failed connect leaves its error on the socket.
                if let Some(error) = self.stream.take_error()? {
                    return Err(RequestError::Connect(error.into()));
                }
                match self.stream.peer_addr() {
                    Ok(_) => {}
                    Err(error) if error.kind() == ErrorKind::NotConnected => return Ok(None),
                    Err(error) => return Err(RequestError::Connect(error.into())),
                }
                *self.local.insert(self.stream.local_addr()?.ip())
            }
        };
        while !self.unsent.is_empty() {
            match self.stream.write(&self.unsent) {
                Ok(0) => return Err(io::Error::from(ErrorKind::WriteZero).into()),
                Ok(written) => drop(self.unsent.drain(..written)),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(None),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
        let body = http::read_response(&mut self.stream, &mut self.reply)?;
        Ok(body.map(|body| (body, local)))
    }
}

/// The parts of WLED's `/json/si` that say whose colours it shows.
#[derive(Deserialize)]
pub(crate) struct Status {
    state: State,
    info: Info,
}

impl Status {
    pub(crate) fn observation(&self) -> WledObservation {
        let power = if self.state.on { Power::On } else { Power::Off };
        let mode = self.info.lm.as_deref();
        let display = if self.state.lor != 0 {
            Display::Override
        } else if !self.info.live || mode == Some("") {
            Display::Idle
        } else if mode.is_some_and(|mode| mode.eq_ignore_ascii_case("DDP")) {
            Display::Ddp(self.info.lip)
        } else {
            Display::OtherStream(self.info.lip)
        };
        WledObservation { power, display }
    }
}

#[derive(Deserialize)]
struct State {
    on: bool,
    /// Live override: 0 off, 1 until live data ends, 2 until reboot.
    #[serde(default)]
    lor: u8,
    /// Master brightness, 0–255 (the last one set while off).
    #[serde(default)]
    bri: Option<u8>,
}

#[derive(Deserialize)]
struct Info {
    /// Realtime data is shown (or was requested through the JSON API).
    live: bool,
    /// Realtime protocol, such as `"DDP"`; empty for the JSON API's `live`.
    #[serde(default)]
    lm: Option<String>,
    /// Address of the last realtime sender; WLED sends it empty when none.
    #[serde(default, deserialize_with = "sender")]
    lip: Option<IpAddr>,
    #[serde(default)]
    leds: Option<Leds>,
}

/// An empty `lip` is no sender. Neither is one that is not an address (some
/// firmware may print a form `IpAddr` does not read): the rest of the reply
/// still counts.
fn sender<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<IpAddr>, D::Error> {
    let lip = Option::<String>::deserialize(deserializer)?;
    Ok(lip.and_then(|address| address.parse::<IpAddr>().ok().map(|ip| ip.to_canonical())))
}

#[derive(Deserialize, Clone, Copy)]
struct Leds {
    /// WLED's total length: every LED on every output it drives.
    count: u32,
}

/// What scales realtime colours, and the gamma it raises them to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Realtime {
    /// "Force max brightness": realtime colours ignore `bri`.
    force_max: bool,
    /// The brightness factor, percent; WLED's default is 100.
    scale: u8,
    /// The gamma WLED passes its brightness through; linear when off.
    brightness_gamma: Gamma,
    /// The colour gamma; `None` when the configuration does not give it.
    gamma: Option<Gamma>,
}

/// The parts of WLED's `/json/cfg` that scale realtime colours. A missing
/// field takes WLED's default, except the gamma, which is then unknown.
#[derive(Deserialize)]
struct Config {
    #[serde(rename = "if")]
    interfaces: Interfaces,
    #[serde(default)]
    light: Light,
}

#[derive(Deserialize)]
struct Interfaces {
    live: Live,
}

#[derive(Deserialize)]
struct Live {
    #[serde(default)]
    maxbri: bool,
    /// "Disable realtime gamma correction".
    #[serde(default, rename = "no-gc")]
    no_gamma: bool,
}

#[derive(Deserialize)]
#[serde(default)]
struct Light {
    #[serde(rename = "scale-bri")]
    scale: u8,
    #[serde(rename = "gc")]
    gamma: GammaCorrection,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            scale: 100,
            gamma: GammaCorrection::default(),
        }
    }
}

/// `light.gc`: the gamma for brightness and for colour, each reported as 1
/// when off. Brightness gamma is off by default.
#[derive(Deserialize, Default)]
#[serde(default)]
struct GammaCorrection {
    bri: Option<f32>,
    col: Option<f32>,
}

impl From<Config> for Realtime {
    fn from(config: Config) -> Self {
        let gamma = if config.interfaces.live.no_gamma {
            Some(Gamma::LINEAR)
        } else {
            config.light.gamma.col.and_then(Gamma::new)
        };
        Self {
            force_max: config.interfaces.live.maxbri,
            scale: config.light.scale,
            brightness_gamma: config
                .light
                .gamma
                .bri
                .and_then(Gamma::new)
                .unwrap_or(Gamma::LINEAR),
            gamma,
        }
    }
}
