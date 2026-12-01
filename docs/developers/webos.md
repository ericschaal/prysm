# LG TV: processes, lifecycle and files

Installation for users: [LG TV](../users/webos.md). Building packages:
[packaging](packaging.md#webos). Why two packages and a supervisor:
[decision](decisions/2026-11-12-two-tv-packages.md).

> The full package has been exercised on a rooted LG TV with WLED. See the
> [hardware acceptance runner](acceptance.md#tv) for the lifecycle checks
> and the [processor benchmark](../../research/processing/2026-11-15-sampler-speed/README.md)
> for sampler measurements.

> **Safety.** Work only with Prysm's own files: the app and service
> directories, its Luna manifests, its boot hook and `/var/lib/io.github.ericschaal.prysm`.
> Never overwrite the TV's system partitions (kernel, rootfs, tvservice) or
> LG's manifests. Builds do not deploy.

## Processes

A hung LG capture call can only be recovered by killing the process that made
it. Capture therefore runs in a worker process under a supervisor.

| Installed as | Full package | Slim package | Owns |
| --- | --- | --- | --- |
| `prysm-webos-service` (Luna-activated, root) | bin `prysm-webos-service` | bin `prysm-webos-slim-service` | Luna name `io.github.ericschaal.prysm.service`, TV power and video, preferences, the intent, worker start/stop/kill, setup and uninstall |
| `prysm-webos-worker` (child) | `prysm-webos`: engine, webOS capture, WLED, portal on `0.0.0.0:8787` | `prysm-webos-slim`: webOS capture, H.264 or raw stream to a desktop Prysm | Capture and everything after it |

The flavour is compiled into each supervisor binary, and each package ships
only its own pair, so a supervisor cannot start the other package's worker.
Code: [webos-service](../../crates/hosts/webos-service/src/lib.rs),
[webos](../../crates/hosts/webos/src/main.rs),
[webos-slim](../../crates/hosts/webos-slim/src/main.rs),
[webos-link](../../crates/engine/webos-link/src/lib.rs).

## Supervisor and worker

The link between them (arguments, commands on the worker's stdin, events on
its original stdout, one JSON object per line) is
[webos-link](../../crates/engine/webos-link/src/lib.rs). The worker's first
statement keeps that stdout for events and points fd 1 at stderr, so
logging and vendor output cannot reach the stream.

- **Liveness.** A worker reports status on every change and every 5 s;
  15 s of silence is a hang. Stop sends TERM, then KILL 8 s later. No
  replacement starts until the old process is reaped; a worker still not
  reaped 8 s after its KILL is let go, and the TV app asks to restart the
  TV, since it may still hold the capture.
- **Recovery.** A failure carries its escalation, read in one place
  ([`recovery.rs`](../../crates/hosts/webos-service/src/machine/recovery.rs)).
  The supervisor replaces a failed worker at most once, then asks the
  person; there is no cooldown or backoff. The allowance comes back when a
  worker finishes initialization, or with a choice of the person or the TV
  (a lighting target, standby, a new Prysm address).
- **Logs.** The TV starts the supervisor with stderr on `/dev/null`, so it
  keeps the last 20 lines of the worker's stderr and of its own log in the
  state's `log`, which the TV app shows under **View diagnostics**
  ([debugging](debugging.md#logs)).
- **Parent death.** The worker stops when its supervisor dies (parent-death
  signal, stdin closed) and releases the capture tap as in any stop. Nothing
  SIGKILLs it then: a worker that died with the TV UI capture open was once
  seen to leave the TV's capture locked until a reboot. Later kill tests did
  not reproduce it (eight kills, each recovered in 1–2 s without a TV
  restart), so it is rare, not excluded. Until it exits it holds the capture
  lock `/tmp/prysm-capture.lock`, so no other worker opens a tap meanwhile
  ([`guard_parent`](../../crates/engine/webos-link/src/worker.rs)).
- **TV UI capture.** Without video the capture takes the TV UI. A missing
  `libhalgal` (or one of its symbols) or `/dev/gfx` turns that off until the
  next capture source opens. Any other UI failure stops the tries until the
  video signal changes, never on a timer: a UI tap can fail for good, as the
  lock above shows. The capture thread waits for a change of the video
  signal without polling
  ([native loop](../../crates/adapters/capture-webos/src/source/native.rs)).
- **Video capture failures.** Each has one row in the
  [classification](../../crates/adapters/capture-webos/src/classify.rs).
  Before each video tap opens, the worker checks its capture client names
  with Luna, and a failure ends the capture source
  ([vtcapture.rs](../../crates/adapters/capture-webos-sys/src/vtcapture.rs)). A
  buffer status 12 (the TV's resource policy took the capture) or a plane
  status 13 (no video plane, as under AirPlay mirroring) releases the tap
  and waits for the next change of the video signal (not yet verified on
  hardware).
- **The TV refuses to capture a video.** `vtCapture_init` answers 17.
  Observed on one TV (webOS 10.3.2): AirPlay video was refused on every
  attempt in two sessions; one YouTube video start in about fifteen was
  refused and stayed refused until the next video. The cause is not known.
  The TV's capture-permission service (`com.webos.service.capturepermission`)
  refuses Prysm's supervisor: it is reserved to the TV's own capture
  services. A refused capture keeps its driver created and is initialized
  again only when the video signal changes; no timer runs. The driver's
  release can hang in the vendor's destructor
  ([cleanup diagnosis](../../research/webos-capture/2026-11-01-lifecycle/cleanup-diagnosis.md#video-release-has-a-reproduced-lost-wakeup-race)),
  so it is released only when video becomes unavailable, when capture
  stops, or after a failed initialization. Keeping a driver that answered
  not ready across a change of app is not yet verified on hardware. The TV
  app shows **Video can’t be captured**; it is not a failure.
- **When a worker runs.** While the TV is on (active or screen saver) and,
  for slim, while capture is enabled and `prysm_address` is set. Video is
  reported unavailable unless the TV is active. The supervisor keeps its last
  full target or slim enablement in `/run/io.github.ericschaal.prysm-resume.json`
  for the current boot; after a reboot slim follows **Start with TV**
  (`autostart`) and the full worker reconciles with the lights. On the first
  upgrade from the persistent `resume.json` format, slim also follows
  **Start with TV**.

The slim worker follows the receiver's stream request and closes capture
while the receiver has stopped the stream. An encoder failure is reported
and refused until the desktop asks for another encoding: nothing falls back
on its own. A second TV that connects takes the stream over, and the first
stops until its worker restarts, so two TVs never take the stream from each
other in turn. Its link states are kept in one place
([`Report`](../../crates/hosts/webos-slim/src/link.rs)); the wire
protocol is [capture-remote](../../crates/adapters/capture-remote/README.md).
Each worker's stop fits its 6 s stop deadline before the supervisor's 8 s
KILL, as its host asserts at compile time. Not bounded, and so not counted:
the slim hardware encoder's PLAYING transition when a send opens it, and its
NULL transition when it closes.

## Supervisor state machine

Every rule above is one sans-IO machine,
[`Machine::handle(Input, now) -> Vec<Effect>`](../../crates/hosts/webos-service/src/machine.rs).
A worker is spawned only from idle, and only a reaped (or let-go) exit
leaves running or stopping, so a worker is always reaped before the next one
starts. Time is an argument, so its tests are tables without sleeps.

The driver ([service.rs](../../crates/hosts/webos-service/src/service.rs))
runs it on the GLib thread without polling and arms one timer for the
machine's next due time. It needs only GLib 2.0 functions, looked up when
the library loads, so a missing one stops the supervisor at its start. The
wake socket is watched through an IO channel rather than
`g_unix_fd_source_new`, which exists only since GLib 2.36, because the
repository records the TVs' GLib only for webOS 25 (2.72.3).

| Seam | On the TV | In tests |
| --- | --- | --- |
| `Bus` | [luna.rs](../../crates/hosts/webos-service/src/luna.rs) over `prysm-webos-luna-sys` | a recording bus |
| `Launcher`, `Worker` | `ProcessLauncher`: pipes, reader threads, signals, reaping | scripted fakes; `sh` scripts as workers |
| `PreferencesStore` | `FileStore` | `MemoryStore` (feature `testkit`) |
| `Installer` | `FsInstaller`: manifests, boot hook, bounded `ls-control` and `luna-send` | a temporary root with script stubs |

## Luna API

Service `io.github.ericschaal.prysm.service`: `getState` (any caller,
subscribable), `setPreferences`, `setTarget` (full), `setEnabled` (slim) and
`uninstall` (the app only, checked by LS2 application ID). Each package
refuses the other's lighting method. `setTarget { target }` takes `off`,
`screen_sync`, `effects` or `remembered`; `setEnabled { enabled }` says
whether slim capture streams (slim has no target: the desktop Prysm decides
what the lights do). The state carries the fields both packages share and
the installed package's own, tagged by `flavor`; what the person is asked
is the worker's `problem`. API version 5 (the document's `info.version`).
Types: generated `@prysm/contracts/luna` from
[schema.rs](../../crates/hosts/webos-service/src/schema.rs).

Values the service sends are open, as on HTTP
([decision](decisions/2026-11-22-open-response-enums.md)): the app reads a
newer `target` or worker `phase` as `unknown` (never off or stopped; a phase
shows "Updating…" with no start or stop), a newer `asked` step or fix as
`try_again`, a newer full `lights` issue in general words ("Not showing
screen sync"), a newer slim `link.state` as starting, a newer
`link.encoding` as sent, and a newer `flavor` as a state it cannot show
(`readState` in [webos-platform](../../frontend/packages/webos-platform/index.ts)).
Requests stay closed: the service refuses a value it does not know. An
absent value is omitted, never `null`. Preferences hold only `autostart`
and, for slim, `prysm_address` (the desktop Prysm's portal address, where
frames go); picture settings live in a portal, never in Luna.

A failed call replies `{ "returnValue": false, "errorKind": …, "errorText": … }`,
with the kinds in [service.rs](../../crates/hosts/webos-service/src/service.rs).
`errorKind` is open: the app reads a kind it does not know, and LS2's own
replies without one, as `unknown`, and shows `errorText` either way. It is
not `errorCode`, which LS2's own replies use for a number.

`tv.json` is shared by both packages (they install as the same app) and
read tolerantly: each package reads the fields it owns and writes every other
field back as read. A file that cannot be read is reported in `unreadable`,
the defaults apply, and the file is left as it is until the next
`setPreferences` replaces it.

The TV app sets the service up through the Homebrew Channel's `exec` of
`setup.sh`, because the service does not exist yet at that point.

## Files on the TV

| Path | Purpose |
| --- | --- |
| `/media/developer/apps/usr/palm/applications/io.github.ericschaal.prysm/` | TV app |
| `/media/developer/apps/usr/palm/services/io.github.ericschaal.prysm.service/` | Supervisor, worker, `setup.sh`, Luna role/service files, licences |
| `/var/luna-service2/manifests.d/io.github.ericschaal.prysm.supervisor.json`, `io.github.ericschaal.prysm.worker.json` | Luna role registration, written by `setup` |
| `/var/lib/webosbrew/init.d/io.github.ericschaal.prysm` | Boot hook; runs `setup` at boot |
| `/var/lib/io.github.ericschaal.prysm/tv.json` | Preferences (supervisor) |
| `/run/io.github.ericschaal.prysm-resume.json` | Supervisor intent for the current boot |
| `/var/lib/io.github.ericschaal.prysm/settings.json` | Full only: portal settings (worker's engine) |

`prysm-webos-service setup` writes the manifests and boot hook, rescans Luna
and activates the service, all with bounded waits. A manifest or hook that
is Prysm's from any release is replaced atomically; anything else is
refused, and a manifest that is not JSON must be deleted before setup runs
again. Setup must run after every install or update: IPKs carry no install
scripts, so installs through Homebrew Channel or the TV's own UI cannot run
it.

The Luna method `uninstall` (only the app may call it) replies at once,
stops the worker gracefully, then removes the hook and manifests, rescans and
exits. The `uninstall` subcommand only deregisters; it does not stop a
running Prysm. Preferences and settings survive an uninstall. Remove the
setup before the app, or the registration stays behind. Removing the app,
or installing over it, ends a running Prysm abruptly, so `install-ipk.sh`
and the acceptance runner first call the Luna `uninstall` and wait until no
Prysm process is left (refusing to install while one remains).

Nothing detects or migrates the old `io.prysm.capture` app; it must be removed
first.

## TV app

Arrows move focus between two columns and within rows, OK chooses, Back
closes one dialog level and then asks before closing. Closing the app leaves
the service running. The bus has two replies, both observed on a TV with
`errorCode` -1 and no `errorKind`, saying it cannot give the service:
`Service does not exist: <name>.` (never registered) and
`<name> is not running.` with `serviceName` (installed or updated without
setup, and sent to a subscriber when the service ends). On a live
subscription such a reply only ends it, and the app subscribes again 3 s
later; a fresh call answered so means the bus cannot start the service, and
the app shows **Prysm needs setting up**.
Source: [TV UI](../../frontend/packages/tv-ui/app.tsx);
local demo: [frontend](frontend.md#webos-tv-app).
