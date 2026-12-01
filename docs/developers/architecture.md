# Architecture

```text
video source ──frames──▶ Prysm engine and session ──colours──▶ LED output (WLED)
                                 ▲   │
                       commands  │   │ state
                                 │   ▼
                     surfaces: web portal, terminal, TV link
```

**Concurrency lives in one runtime; adapters are plain blocking objects.**
The rule and its reasons are a
[decision](decisions/2026-11-12-one-runtime-plain-adapters.md).
Where each crate lives, and which host has which adapters:
[workspace](workspace.md).

## Owners

| Owner | Where | Owns |
| --- | --- | --- |
| Engine | [`prysm-runtime` engine.rs](../../crates/engine/runtime/src/engine.rs) | One Tokio task and the only mailbox: settings, revision, lighting target, calibration pattern, at most one session. |
| Session | [session.rs](../../crates/engine/runtime/src/session.rs) | One OS thread per lighting run: the source, the processor and the output. |
| Adapters | [`crates/adapters`](../../crates/adapters) | One trait each, no channels or state machines: `FrameSource`, `LedOutput`, `SettingsStore`, `FrameSink`. |
| Surfaces | [`crates/surfaces`](../../crates/surfaces) | Ways in and out: the web portal, the terminal UI, the TV links. Each gets an `EngineHandle` and a `Shutdown`. |
| Hosts | [`crates/hosts`](../../crates/hosts) | Executables: a list of adapters and surfaces, plus process options. |

Ports and settings types are in [`prysm-ports`](../../crates/engine/ports/src/lib.rs).
[`prysm-core`](../../crates/engine/core/src/lib.rs) (frame and colour types, colour
correction) and [`prysm-processor`](../../crates/engine/processor/src/lib.rs) are shared by the
runtime and the adapters; keep application, serialisation and runtime code out
of `prysm-core`.

## Adapters, surfaces and hosts

An adapter is one object behind one trait, with no channels, `select!`,
identities or lifecycle state machine of its own. Opening is construction:
each adapter registers a factory under its kind (`device`, `remote`, `wled`,
...) with typed settings, which it validates itself; the `Registry` erases the
type, so persisted capture and output settings are `{ "kind": "...", ... }`
and the engine and settings file name no adapter. A push-style backend (a
callback, a native capture thread) runs on an
[`OwnerThread`](../../crates/engine/ports/src/owner.rs), which keeps only
the newest frame.

A surface (`Surface<H>` in [surface.rs](../../crates/engine/runtime/src/surface.rs))
gets an `EngineHandle` in a full host, or `()` under a
[`Forwarder`](../../crates/engine/runtime/src/forwarder.rs): the session loop
with a `FrameSink` in place of the processor and output, for a capture-only
host such as the slim TV worker. A surface that fails is reported in the
state; lighting goes on without it. A host is a builder list of adapters and
surfaces, so a new capture source, LED driver or TV platform is a new adapter
crate and one builder line ([extending](workspace.md#extending)).

## Commands and state

- Commands (`SetTarget`, `ReplaceSettings`, `SetCalibration`) are handled one
  at a time, in order, and answer once applied. A command finishes even if its
  caller disconnects.
- State is one watched `Snapshot`. Observers always see the latest value,
  never a queue.
- Settings changes are validated, persisted, then applied, without a
  process restart. Processing-only changes reach a running session at the
  next frame; capture or output changes stop the session and start a new
  one, the same path as off then on. If applying fails, the settings stay
  saved and the session carries the failure.
- A calibration pattern is not a session and not a setting: it is state
  beside the target ([calibration](calibration.md)).
- The revision starts at a random value in each process, so a page holding a
  revision from before a restart gets a conflict.
- A settings file that cannot be read or decoded starts the host
  unconfigured, its cause reported as the failure until a save; the file is
  left as it is
  ([settings file](../../crates/adapters/settings-file/README.md#unreadable-files)).
  Loaded settings that no longer validate are kept and reported as the
  failure.
- A save that the store refuses leaves the engine's settings as they were;
  a save the store took is installed even if the file's directory could not
  be synced, so the engine always holds what the next start loads.

## What a capture delivers

Whoever owns the hardware answers for it, in three tiers:

1. `validate` (no hardware) refuses only what can never work anywhere:
   protocol and format bounds. The settings schema's limits are at least as
   wide as any hardware's answer.
2. `SourceFactory::modes` says what the hardware selected by the settings
   delivers now, as [`Modes`](../../crates/engine/ports/src/modes.rs): ranges where
   it takes any value in them, fixed modes where it offers fixed ones,
   unknown only when it cannot be asked. The portal serves it as
   `POST /api/v1/capture/modes`, off the engine's mailbox.
3. `open` is the authority: each capture adapter checks the settings against
   its known modes there, so the failure names the field and what is
   delivered.

<a id="processing-and-color"></a>

## Processing and colour

The session thread pulls the newest frame from the source, runs the
`PrysmProcessor` (black-bar detection, sampling, smoothing, colour boost,
dark-scene glow, colour correction, brightness) and writes `EdgeColors` to the
output. Sources replace untaken frames instead of queueing them, so latency
does not build up. Processing assumes sRGB; the file source tone-maps HDR
before it. A picture above 640x360 is sampled as its copy scaled down to
640x360, so the cost and the detail are the same at any capture size.

The WLED output encodes the linear colours for the gamma WLED applies, read
from its configuration (sRGB until read;
[`observe.rs`](../../crates/adapters/output-wled/src/observe.rs)). Unless the
output's `dither` is off, it dithers each LED between the two light levels
WLED can show around the wanted light, so dim colours average out across the
strip without flicker
([`dither.rs`](../../crates/adapters/output-wled/src/dither.rs)). WLED's
current limiter, RGBW auto-white and colour correction are not modelled.

One exception to "concurrency lives in one runtime": inside its blocking
call, the processor splits the sampler's independent loops across a small
thread pool it owns (half the cores, at most three threads, never rayon's
global pool) and joins them before returning; the colours do not depend on
the thread count. On the TV two threads take a 640x360 frame from 11 to
7 ms ([decision](decisions/2026-11-14-parallel-sampling.md)).

Preview and LED-colour streams are demand-driven: with no viewer, the session
publishes nothing and nothing is encoded. See
[portal contract](../../crates/surfaces/web-portal/HTTP-CONTRACT.md#preview).

## Shutdown ordering

One session owner orders stop, source close, output release and thread join,
on every exit, failures included. It chooses the output action from the
current intent when release is due: Screen sync failure attempts Off, a
handoff to Effects preserves the device's display, explicit Off is attempted
once, and superseded commands cannot issue a late Off against a new mode. A
source that ends normally clears Screen sync.

Commands have no deadline of their own, nor do the portal's replies; each
adapter bounds its blocking calls instead (`COMMAND_LIMIT` in the runtime,
the WLED output's limits in
[output.rs](../../crates/adapters/output-wled/src/output.rs)), and a stop
cuts an output call in flight. Each host asserts at compile time, with
[`prysm_host::stops_in_time`](../../crates/hosts/common/src/lib.rs), that
every source it registers stops within its deadline: 10 s in the desktop
hosts, 6 s on the TV. Native watchdogs stay inside the capture adapters.

A session that does not finish within the deadline puts the engine in a
single `Faulted` state that names the outstanding step and accepts only
shutdown; so does a source whose release is not confirmed (phase
`source_unreleased`), since it may still hold its device. As a backstop,
shutdown gives the engine's blocking adapter and settings calls one shared
grace; a call still running then is abandoned on its thread, and the process
exits without waiting for it. Host shutdown stops the session with the
output idled off; requests still queued behind it are refused.
