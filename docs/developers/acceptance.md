# Hardware acceptance runner

The runner, the package [`scripts/acceptance/prysm_acceptance`](../../scripts/acceptance/prysm_acceptance/run.py),
checks Prysm's artifacts on real devices: WLED, a capture card, a Linux
computer over SSH, and both TV packages. It is run by hand, never by CI or a
build, and it never builds unless asked to (`--prepare`): it tests the
artifacts the configuration names (`cargo xtask dist`,
[packaging](packaging.md#artifacts-in-dist)). A run writes its report
(`report.xml`, JUnit) and evidence (snapshots, logs, backups) to
`work/acceptance/<time>-<stage>/`, which is not tracked. Copy what matters
into [research](../../research/README.md).

It tests what unit and end-to-end tests cannot: real devices (a capture
card, WLED, the TV, the feed), the artifacts as they are delivered
(installed, started, restarted and removed on the real system), the whole
chain from a colour on the screen to that colour on the right LEDs, and what
takes time or a person (soaks, the `eyes` stage). A check that a fake could
prove belongs in the unit or end-to-end tests, which run in CI. The runner
has no copy of Prysm's API: it types only the fields its checks read, checks
the closed sets it names against the generated contracts, and re-implements
no product logic.

```sh
cp scripts/acceptance/config.example.toml scripts/acceptance/config.toml   # then fill in
cargo xtask dist mac                                                        # the artifact under test
uv run --no-dev --project scripts/acceptance acceptance host mac --dry-run
uv run --no-dev --project scripts/acceptance acceptance host mac --source file
uv run --no-dev --project scripts/acceptance acceptance host mac --source device [--display-check]
uv run --no-dev --project scripts/acceptance acceptance host linux [--source file|device]
uv run --no-dev --project scripts/acceptance acceptance host linux --delivery deb|image
uv run --no-dev --project scripts/acceptance acceptance tv full --tv-is-free
uv run --no-dev --project scripts/acceptance acceptance tv slim --receiver mac|linux --tv-is-free
uv run --no-dev --project scripts/acceptance acceptance all [--tv-is-free] [--prepare]
uv run --no-dev --project scripts/acceptance acceptance eyes
uv run --no-dev --project scripts/acceptance acceptance restore-wled work/acceptance/RUN/CELL/wled-snapshot.json
uv run --no-dev --project scripts/acceptance acceptance settings restore tv|linux work/acceptance/RUN/CELL/prysm-backup.json
```

It needs Python 3.11+ and [uv](https://docs.astral.sh/uv/); `uv run
--project scripts/acceptance` installs it into `scripts/acceptance/.venv`. A
bench run needs no dev group (`--no-dev`). `--dry-run` prints every command
and HTTP call the run would make (TV commands as they run there) and
contacts nothing; read it before a first run. Exit codes: 0 when nothing
failed (skips allowed), 1 on a failure, 2 on bad usage, 3 when `--prepare`
failed. `config.toml` (ignored by git) describes the bench, key by key, as
[`config.example.toml`](../../scripts/acceptance/config.example.toml) does;
no address is written in the code.

## Stages

| Stage | Needs | Person |
| --- | --- | --- |
| `host mac` | WLED; `[mac] binary`; FFmpeg 9+ for the file source, or a capture card (`[mac] device`; with a feed: FFmpeg, and for the Chromecast adb) | Only for `--display-check` set-up |
| `host linux` | WLED; `[linux] binary` and `target`; over SSH a key the runner can use without a prompt; FFmpeg here for the clip; FFmpeg 9+ on the target for the file source, or a capture card on it (`[linux] device`; with a feed: adb here) | No |
| `host linux --delivery deb` | As the device cell, with `[linux] deb` instead of `binary`, an SSH target with passwordless sudo and no Prysm installed (or `[linux] installed = "replace"`) | No |
| `host linux --delivery image` | As the device cell, with `[linux] image`, an SSH target with Docker and its compose plugin 2.24.4+ for the ssh user, and no `prysm-headless:local` image | No |
| `tv full`, `tv slim --receiver mac\|linux` | `--tv-is-free` (the owner says the TV may be used now); WLED; `[tv] target` and the package (`ipk_full`, `ipk_slim`); slim: the receiver's `[mac]` or `[linux] binary`; no Prysm on the TV (or `[tv] installed = "replace"`); nobody using the TV; FFmpeg and PyChromecast for the clip cast to it | Standby and wake; accepting the TV's prompt for the first cast from this computer |
| `all` | Whatever each host cell needs, and with `--tv-is-free` each TV cell's; a cell without it is skipped | As its cells |
| `eyes` | A portal (the TV's, or `--portal`) | Every step |

A cell whose artifact, tool or device is missing is a SKIP with the reason;
a cell named on the command line fails instead. Other arguments go to
pytest, so `-k fps`, `-m file` or `-x` select and stop as pytest does.
`--prepare` first runs one `cargo xtask dist` for the chosen cells'
configured artifacts ([`prepare.py`](../../scripts/acceptance/prysm_acceptance/prepare.py))
and stops with exit code 3 before anything is contacted if it fails.

Every fixture undoes what it set up, in reverse order, also after a failure,
Ctrl-C, SIGTERM or SIGHUP. What each fixture and check does is its
docstring, and its dry-run plan; there is no separate table of steps.

### host

The host cells, in
[`host_cells.py`](../../scripts/acceptance/prysm_acceptance/host_cells.py),
are `mac-binary-file`, `mac-binary-device`, `linux-binary-file`,
`linux-binary-device`, `linux-deb-device` and `linux-image-device` (the
package and the image have no file source). They start Prysm with
temporary settings (WLED output, neutral processing, the cell's capture),
check the version, Screen sync, the frame rate, the colours, WLED effects,
WLED's brightness and a clean SIGTERM exit, and restore WLED last.

#### Run the Mac file cell

```sh
cargo xtask dist mac          # dist/prysm-headless-macos-arm64 and dist/manifest.json
uv run --no-dev --project scripts/acceptance acceptance host mac --source file
```

with `[wled] address`, the `[leds]` counts and `[mac] binary` set. For a
rehearsal without lights, run the stand-in
`uv run --project scripts/acceptance fake-wled --ddp 127.0.0.1:4048` and
give `--wled 127.0.0.1:18080`; any build of prysm-headless works there
(`binary = "target/debug/prysm-headless"`; without a manifest the version
check is a skip).

#### Run the Linux cells

```sh
cargo xtask dist linux-arm64   # dist/prysm-headless-linux-arm64 (linux-amd64 for x86_64)
uv run --no-dev --project scripts/acceptance acceptance host linux --dry-run
uv run --no-dev --project scripts/acceptance acceptance host linux --source device
cargo xtask dist deb-arm64 image-arm64   # or: acceptance host linux --delivery deb --prepare
uv run --no-dev --project scripts/acceptance acceptance host linux --delivery deb
uv run --no-dev --project scripts/acceptance acceptance host linux --delivery image
```

`[linux] target` is `"ssh://USER@HOST"`, or `"local"` for the binary cells.
HOST is also where the runner reaches Prysm over HTTP, so it must resolve
here (an ssh config alias does not), and ssh runs with `BatchMode=yes`.
Prefer the stable `/dev/v4l/by-id/…-video-index0` link for `device`:
`/dev/videoN` can change between boots. The file source needs FFmpeg 9+ in
the target's non-interactive ssh environment, so `linux-binary-file` is
skipped on Debian 13's FFmpeg 7.

The binary cells write only in `~/.prysm-acceptance/RUN` on the target and
remove it at the end. After a hard kill of the runner, Prysm and that
directory stay behind, and the next run reports the port in use: stop it
with `kill $(cat ~/.prysm-acceptance/RUN/headless.pid)`, remove the
directory and use `restore-wled`. The package and image cells treat the
target as a test bench: nothing of Prysm may be there before the run, and
nothing is left after it
([`host_deb.py`](../../scripts/acceptance/prysm_acceptance/host_deb.py),
[`host_image.py`](../../scripts/acceptance/prysm_acceptance/host_image.py)).

#### The host seam

Every host cell runs the same checks through one interface, `Host` in
[`host.py`](../../scripts/acceptance/prysm_acceptance/host.py). How Prysm
arrives (`Delivery` in `options.py`) changes only the seam:

| Seam | Deliver | Start and stop | Logs | Colours stream read |
| --- | --- | --- | --- | --- |
| Binary, local (`LocalBinary`) | none | child process, SIGTERM | file | here |
| Binary, SSH (`SshBinary`) | copy to a run directory | over SSH, listening on the LAN | fetched file | on the target |
| Package, SSH (`SshDeb`) | copy, `apt-get install` | systemd unit | `journalctl` | on the target |
| Image, SSH (`SshImage`) | copy, `docker load` | `docker compose` | `compose logs` | on the target |

A cell is one more `Cell` in `CELLS` in
[`options.py`](../../scripts/acceptance/prysm_acceptance/options.py). A new
delivery is one more `Host` in its own module with its own command
templates, chosen in `_seam` in `host_cells.py`; a check of what only that
delivery adds is marked `@only(Delivery.X)`, so dropping a delivery is
dropping its module, templates, cell and those checks.

#### The test clip and the colour check

The clip ([`edges_clip.py`](../../scripts/acceptance/prysm_acceptance/edges_clip.py))
has a coloured band along each edge whose colours step one corner on,
clockwise, every 2 seconds. The colour check reads Prysm's colours stream
for 10 s and requires each edge to show the clip's step, in rotation order,
2 s apart. So it fails on a wrong colour, a mirrored or swapped edge, a
frozen picture or steps at the wrong pace.

The stream is read and timed on the device Prysm runs on (over SSH with a
short python3 reader, which is why a remote target needs `python3` and
`timeout`), so a network between that device and this computer delays the
events without shifting their times and cannot fail the pace. What it does
not prove: the delay from the screen to the LEDs; a picture turned by a
quarter or half turn (it looks like another step); and the LEDs' order on
the strip, since the stream carries Prysm's edges before they are put in
WLED's order. The `output-wled` unit tests cover that order; on the bench
only a look at the lights does.

#### The feed into the capture card

A capture card shows whatever is plugged into it. To compare the edges with
a known picture, the bench needs a feed the runner controls on the card's
HDMI input; without one the colour check can only say "not black". The file
source needs no feed. The supported feed is a Chromecast with Google TV,
`[mac.feed.chromecast]` (or `[linux.feed.chromecast]`): over ADB the runner
keeps it awake (put back at the end), serves the generated clip from this
computer and casts it
([`feed_chromecast.py`](../../scripts/acceptance/prysm_acceptance/feed_chromecast.py)).

One-time set-up of the Chromecast:

- set it up with the Google Home app on the same Wi-Fi network as this
  computer;
- enable Developer options (Settings > System > About, select Android TV OS
  build seven times), then USB debugging; connect it to this computer by USB
  (recommended: that also powers it), run `adb devices` and allow this
  computer on the TV; set `adb_serial` to the serial `adb devices` lists;
- wireless instead of USB: enable Wireless debugging, pair once with
  `adb pair HOST:PAIRPORT CODE` (Settings > System > Developer options >
  Wireless debugging > Pair device), then before each run
  `adb connect HOST:PORT` with the port that screen shows (it changes) and
  set `adb_serial = "HOST:PORT"`. The runner does not pair or connect.

Remove the section when nothing the runner controls feeds the card.

### tv

The TV cells, in
[`tv_cells.py`](../../scripts/acceptance/prysm_acceptance/tv_cells.py), are
`tv-full` (`acceptance tv full`), and `tv-slim-mac` and `tv-slim-linux`
(`acceptance tv slim --receiver mac|linux`), where the slim package streams
to a receiver on that platform. Each needs `--tv-is-free`: without it `tv`
refuses (exit code 2, also with `--dry-run`) and `all` runs no TV cell. The
TV is the owner's daily device, not a bench: a run starts and ends with no
Prysm on it ([An installed Prysm](#an-installed-prysm-installed)).
`--tv-is-free` includes standby and reboot checks. Remove `auto_standby`
from older configuration files.

The checks any TV runs are in
[`tv_checks.py`](../../scripts/acceptance/prysm_acceptance/tv_checks.py) and
reach the TV only through the `Tv` protocol in
[`tv.py`](../../scripts/acceptance/prysm_acceptance/tv.py) and Prysm's HTTP
API; `WebosTv` in [`webos.py`](../../scripts/acceptance/prysm_acceptance/webos.py)
implements it. A [test](../../scripts/acceptance/tests/test_acceptance_tv.py)
keeps `tv.py` and `tv_checks.py` free of webOS. To run one check, select it
by name: `acceptance tv slim --receiver mac --tv-is-free -k reboot_autostart_on`.

The package is installed the way that works on webOS 10
([packaging](packaging.md#webos)) and removed at the end, Prysm stopped
first. While a Prysm process still runs, the app is not removed and the
teardown fails: removing it would end Prysm abruptly, which can leave the
TV's capture locked ([LG TV](webos.md#supervisor-and-worker)).

#### The TV's states

No check measures whatever the TV happens to show. Each check that measures
declares a state (video: the clip cast to the TV; UI: Prysm's own app in
front); the runner sets it, confirms it from the TV's own services, and only
then measures. It never trusts the Cast receiver's status for that: the
receiver still says `PLAYING` after another app has taken the screen.

#### The clip cast to the TV

The runner casts the clip to the TV's Cast receiver on port 8009 (no
discovery, no ADB) with a subtitle track as a stand-in for the TV's menus,
so a capture with the UI sees it and one without does not
([`feed_cast.py`](../../scripts/acceptance/prysm_acceptance/feed_cast.py)).
The TV asks a person to allow the first cast from this computer; the runner
then asks on the terminal to accept it with the remote (`y` waits 30 s more,
`skip` leaves the video checks failing with that reason). The runner never
accepts the prompt itself.

#### An installed Prysm (`installed`)

One rule for every target that installs Prysm (the TV, and the Linux package
cell with `[linux] installed`; `[mac]` refuses the key): no Prysm before a run
and none after it
([`installed.py`](../../scripts/acceptance/prysm_acceptance/installed.py)).

- `"refuse"` (the default): the cell stops in its preflight, before anything
  changes, and lists what it found.
- `"replace"`: the runner reads what a user would lose through the installed
  Prysm's own API and saves it as `prysm-backup.json` in the cell's run
  directory, then reads the file back and compares it. When the backup
  cannot be taken or does not compare, the cell stops and nothing is
  removed. Otherwise Prysm is uninstalled and must leave nothing. A Prysm
  lighting WLED from anywhere but the TV itself is refused first. A TV
  Prysm that does not stop is left installed.

After `replace`, the end of the run (also after a failure or Ctrl-C) warns
that Prysm was removed and NOT reinstalled: reinstalling the right version
is the user's. Then restore the backup:

```sh
uv run --no-dev --project scripts/acceptance acceptance settings restore tv work/acceptance/RUN/CELL/prysm-backup.json
```

It sends the backup to the reinstalled Prysm through its API (refusing when
no Prysm answers, or on the TV when the other package is installed) and puts
the lighting back as the backup recorded it. The run leaves the TV's data
files in `/var/lib/io.github.ericschaal.prysm` with the run's values (the
runner never deletes them): a later run on `"refuse"` stops on them, and a
later `"replace"` backs up those values, so restore the first run's backup,
as its warning says.

### eyes

One question at a time, answered `y`, `n` or `skip` with an optional note:
the lights match the picture, dark scenes, dithering, the TV app, the portal
on a phone, calibration and a cold boot by unplugging
([`stage_eyes.py`](../../scripts/acceptance/prysm_acceptance/stage_eyes.py)).
`--only NAME[,NAME]` and `--from NAME` select steps; setup and cleanup steps
always run.

## Safety

- **The TV.** Every command the runner can run, on the TV or here, is a
  template in [`commands.py`](../../scripts/acceptance/prysm_acceptance/commands.py); its
  parameters are checked against fixed patterns and nothing from the
  configuration becomes shell text. The TV commands only read, stage the
  package as `/media/developer/temp/io.github.ericschaal.prysm.ipk` (removed after each
  install), install and remove the app through `com.webos.appInstallService`,
  run the package's `setup.sh` and the supervisor's `uninstall`, call
  Prysm's own Luna methods, ask which app is in front, launch or close
  Prysm's own app and bring the home screen to the front (no other app), and
  read Prysm's colours stream on the TV's loopback. Standby with a configured
  MAC calls the TV power service; reboot checks call `/sbin/reboot` over SSH;
  wake-on-LAN packets come from this computer. The runner sends no key or
  input event, and nothing to the TV's settings, input, volume or update
  services. Nothing writes to system partitions or deletes
  `/var/lib/io.github.ericschaal.prysm`.
  [Tests](../../scripts/acceptance/tests/test_acceptance_commands.py)
  enumerate every template and check the paths it names, and every TV command
  the TV cells' plans name ([test](../../scripts/acceptance/tests/test_acceptance_tv.py)). On the Chromecast,
  ADB only reads its state and Wi-Fi address, wakes it and reads or sets
  `stay_on_while_plugged_in`; there is no free-form `adb shell`. To the TV's Cast receiver
  the runner only plays the clip with its subtitle track and stops it; it never answers the TV's prompt.
- **A Linux target.** The binary cells write only in the run directory under
  `~/.prysm-acceptance/` (named by a checked run name, never a path from the
  configuration), signal only their own Prysm's PID, never use sudo, and
  remove the directory at the end. The package cell also changes, with
  `sudo -n` in its `deb.*` templates only: the package's own files through
  apt-get (install, purge), a runtime drop-in under `/run/systemd/system/`,
  the unit's state (`systemctl`), and with `installed = "replace"` an installed
  package (purged after its backup). The image cell changes only Docker's own
  storage (the loaded image, the run's compose project with its container,
  network and volume), without sudo. A test enumerates these templates and
  the paths they may write.
- **Bounded.** Every command has a timeout; `luna-send` runs with its stdin
  held open and a remote `timeout`, as `install-ipk.sh` does, and the colours
  reader on a device under a remote `timeout` too.
- **No Prysm before or after.** A Prysm found on the TV or the package
  cell's target is refused unless `installed = "replace"`, which removes it
  only after a backup that reads back as written, and never reinstalls it
  ([An installed Prysm](#an-installed-prysm-installed)). WLED is snapshotted
  before anything changes (`wled-snapshot.json`; in a TV cell, after the
  replaced Prysm's own lighting stopped) and restored last, after
  Prysm has stopped, also on a failure, Ctrl-C, SIGTERM or SIGHUP; a second
  signal does not cut the restore short. After a hard kill use
  `restore-wled`.
- **The owner decides.** No TV cell runs without `--tv-is-free`.

On macOS, a Local Network refusal (`EHOSTUNREACH`) means the app running the
script needs Local Network access; the runner says so.

## Limits

- Capture on the Mac (`mac-binary-device`) needs the run started from a
  terminal that has camera permission: macOS asks no process started
  elsewhere. Prysm's open of the card then fails with `NoCameraAccess`;
  that failure has not been run on the bench.
- A remote Mac is not implemented, so with the runner on Linux the Mac cells
  are unavailable. Windows as the runner's computer is not a goal.
- Not verified on the bench: `[linux] target = "local"` on a Linux runner
  (the binary cells use the Mac's code; the package and image cells skip it
  as not implemented), `installed = "replace"` on the Linux package cell,
  and on the TV the retry after a failed UI capture open, which only the capture
  adapter's tests exercise.

## Develop the runner

The runner's own code is linted, formatted, type-checked and kept in layers.
`cargo xtask check scripts` runs these checks with the repository's other
Python checks, as CI's `quality` job does; it needs
[uv](https://docs.astral.sh/uv/). The rules, the layers included, are in
[`pyproject.toml`](../../scripts/acceptance/pyproject.toml): Ruff, Pyright in
strict mode, and Import Linter. Only `transport.py` runs commands, and only
`commands.py` builds them. One at a time, from the repository root:

```sh
uv run --locked --directory scripts/acceptance ruff check
uv run --locked --directory scripts/acceptance ruff format --check
uv run --locked --directory scripts/acceptance pyright
uv run --locked --directory scripts/acceptance lint-imports
uv run --locked --directory scripts/acceptance pytest
```

The tests use fakes and contact no device. A real run of the Mac file cell
against prysm-headless and the fake WLED on loopback is opt-in, as it needs a
built binary and UDP port 4048, and CI does not run it (it measures
real-time pace, which GitHub's hosted macOS runner cannot keep):
`cargo build -p prysm-headless`, then
`PRYSM_ACCEPTANCE_BINARY=target/debug/prysm-headless` with the `pytest`
line above (from `scripts/acceptance`, give the path from there).
`test_acceptance_contract.py` checks the fields and requests the runner
relies on against Prysm's generated contracts; after a contract change, run
it with the rest. Pyright comes with its Node.js runtime from PyPI
(`pyright[nodejs]`), so nothing else needs installing.
