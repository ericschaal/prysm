# Build packages

| Package | Built by | Output |
| --- | --- | --- |
| Docker image `prysm-headless` (amd64, arm64) | [Dockerfile](../../packaging/docker/Dockerfile) | Local image, or `prysm-headless-linux-<arch>.tar` in `dist/`, released as `ghcr.io/<owner>/prysm-headless:<version>` |
| Debian package `prysm-headless` | Same Dockerfile, `artifacts` target | `prysm-headless-linux-<arch>.deb`, released as `prysm-headless_<version>_<arch>.deb` |
| TV packages, full and slim | [build-ipk.sh](../../packaging/webos/build-ipk.sh) | `prysm-tv-full.ipk`, `prysm-tv-slim.ipk` in `dist/`, released as `io.github.ericschaal.prysm-full_<version>_all.ipk`, `io.github.ericschaal.prysm-slim_<version>_all.ipk` |

How each package is put together, installed and run:
[packaging README](../../packaging/README.md). Builds never install or
deploy. Release builds: [releasing](releasing.md).

## Artifacts in dist/

`cargo xtask dist TARGET...` writes artifacts under fixed names to `dist/`
(ignored by git) and records each in `dist/manifest.json`:

| Target | File | Built by |
| --- | --- | --- |
| `mac` | `prysm-headless-macos-arm64` (this Mac's architecture) | `npm run bundle`, then `cargo build --release --locked -p prysm-headless --target <this Mac's triple>`, copied from where cargo reports it wrote the binary; macOS only |
| `linux-arm64`, `linux-amd64` | `prysm-headless-linux-<arch>` | The Dockerfile's `artifacts` target |
| `deb-arm64`, `deb-amd64` | `prysm-headless-linux-<arch>.deb` | The same `artifacts` target |
| `image-arm64`, `image-amd64` | `prysm-headless-linux-<arch>.tar` | The Dockerfile's `runtime` target, an archive for `docker load` |
| `tv-full`, `tv-slim` | `prysm-tv-full.ipk`, `prysm-tv-slim.ipk` | `npm run bundle`, then [build-ipk.sh](../../packaging/webos/build-ipk.sh); needs `WEBOS_SDK` (see [webOS](#webos)) |

Before it builds anything, `dist` checks every tool `cargo xtask doctor`
lists for the targets given (for `tv-*` also the webOS SDK, `ares-package`
and Python) and names the ones missing or too old.

Every artifact embeds the portal: the `release` and `webos` profiles fail
without `frontend/dist`, where a debug build would fall back to a "not
built" page ([build](README.md#build-and-run)).

```sh
cargo xtask dist linux-arm64 deb-arm64 image-arm64
docker load --input dist/prysm-headless-linux-arm64.tar   # prysm-headless:local
```

The Docker targets need buildx; a target for the other architecture is
emulated and slow. xtask adds the words of `XTASK_BUILDX_ARGS`, if set, to
every `docker buildx build`; CI passes its layer cache that way. Desktop
release builds keep their symbols, so a panic or backtrace names functions;
only the TV's `webos` profile strips (`Cargo.toml`).

The manifest has one entry per file: the version from `VERSION`, the commit,
whether the tree had uncommitted changes, the SHA-256 and the build time in
UTC. A run from a tree with uncommitted changes ends with a warning. CI
builds its packages with the same command, so they have the same names, and
a release checks every file against its manifest
([releasing](releasing.md#cut-a-release)).

## Docker

```sh
docker buildx build -f packaging/docker/Dockerfile -t prysm-headless:local --load .
packaging/docker/smoke.sh prysm-headless:local
```

Add `--platform linux/arm64` for a Raspberry Pi. The smoke test needs no
hardware ([smoke.sh](../../packaging/docker/smoke.sh)). Examples:
[compose.yaml](../../packaging/docker/compose.yaml),
[compose.truenas.yaml](../../packaging/docker/compose.truenas.yaml).
User guides: [Docker](../users/docker.md), [TrueNAS](../users/truenas.md).

<a id="debian-arm64"></a>

## Debian package

```sh
cargo xtask dist deb-arm64   # or deb-amd64
```

This runs the Dockerfile's `artifacts` target for that platform and writes
`dist/prysm-headless-linux-<arch>.deb`. The binary is built on Debian 12 and
needs glibc 2.34+ and systemd. The package installs a sandboxed
[systemd unit](../../packaging/debian/prysm-headless.service) that runs as a
dynamic user, so it creates no account, and takes its options from the
conffile `/etc/default/prysm-headless`
([source](../../packaging/debian/prysm-headless.default)): an admin adds
options there and never edits the unit. `OPTIONS` belongs to the unit;
Prysm itself reads no environment variable. User guide:
[Debian](../users/debian.md).

## webOS

Requirements: the relocated webOS SDK
([buildroot-nc4](https://github.com/openlgtv/buildroot-nc4)),
`rustup target add armv7-unknown-linux-gnueabi`, `ares-package` from
`npm install --global @webos-tools/cli@3.2.6`, Python 3.9+ and Node.js 24+.

```sh
export WEBOS_SDK=/path/to/arm-webos-linux-gnueabi_sdk-buildroot
cargo xtask dist tv-full tv-slim
```

This bundles the frontend and runs
[build-ipk.sh](../../packaging/webos/build-ipk.sh) for each package. Both
install as the same app (`io.github.ericschaal.prysm`); the binaries are
ARMv7 despite `_all`. The script builds for Cortex-A9 with hardware floating
point and NEON (without them the full worker managed 3 fps at 640 × 360),
and refuses binaries or archives the TV could not run or that would touch
anything outside Prysm's own directories
([`ipk.py`](../../packaging/webos/ipk.py)); the
[packaging README](../../packaging/README.md#webos-tv-packages) lists the
rules, the licences each package carries and the installed layout. The
version comes from [`VERSION`](../../VERSION)
([releasing](releasing.md#the-version-is-one-file)).

Install on a TV: [LG TV](../users/webos.md#1-install). `install-ipk.sh`
stops a running Prysm through its Luna `uninstall` before the install
service would end it abruptly ([webOS](webos.md#files-on-the-tv)).

## TV package checks

Without a TV:

```sh
python3 -m unittest discover -s packaging/webos/tests   # in cargo xtask check scripts
python3 packaging/webos/ipk.py verify dist/prysm-tv-full.ipk
```

The binding check reads the Luna and GLib headers from the webOS SDK. It also checks the VTCapture bindings (the exception bridge, the vendor function types and the test-only ABI probes) and the HAL GAL surface and function types against the checked-in C++ sources and vendor headers.

```sh
WEBOS_SDK=/path/to/sdk cargo xtask codegen --check --luna
```

Without `--check` it regenerates them.

On a TV: [hardware checks](debugging.md#hardware-checks).
