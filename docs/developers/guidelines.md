# Contribution guidelines

## Commits and pull requests

Pull requests are squash-merged: `main` gets one commit per pull request,
and its subject is the PR title. That commit is the one
[Release Please](releasing.md) reads for the version and the changelog, so the
PR title must be a [Conventional Commit](https://www.conventionalcommits.org/)
(`fix(capture-remote): keep the receiver port after a failed save`, `!` for a
breaking change). A title that is not one drops the change, and its version
bump, from the changelog; the `pr-title` check in
[CI](../../.github/workflows/pr-title.yml) fails such a title. Keep the
branch's commits conventional too: although they are discarded on merge, a
single-commit PR's title defaults to that commit's subject. Gas Town opens,
reviews and merges the pull requests.

## Code

- Code is the source of truth. Express behaviour and assumptions in names,
  types, assertions, validation and tests; a comment never states an
  assumption the code could check. Doc comments state contracts.
- Fail fast with a typed error the user can act on. A retry, backoff or timer
  needs an argument that it reaches a working state; otherwise wait for an
  event (source change, user action).
- Prysm is for regular users, not engineers. Each screen asks one plain
  question with one obvious answer; no jargon, error codes or alternative
  routes in the main flow. Technical detail (diagnostics, logs, raw errors)
  is there only for a user who deliberately opens it, behind an advanced or
  diagnostics menu.
- Concurrency lives in `prysm-runtime`. An adapter implements one blocking
  trait from [`prysm-ports`](../../crates/engine/ports/src/lib.rs) and holds no
  mailboxes or lifecycle state machines; a push-style backend may run an owner
  thread that hands over its newest frame
  ([decision](decisions/2026-11-12-one-runtime-plain-adapters.md)). Keep
  application, serialisation and runtime code out of `prysm-core`.
- Settings are strict (`deny_unknown_fields`, ranges, field paths); wire
  messages between separately installed peers are tolerant and keep their own
  types ([decision](decisions/2026-11-22-strict-settings-tolerant-wire.md)).
  Keep [error causes](error-handling.md).
- Engine commands stay ordered; frames are replaced, never queued. Every exit,
  failures included, follows the session's
  [shutdown order](architecture.md#shutdown-ordering): stop, close the source,
  idle the output, join. A capture adapter bounds its own native calls with a
  watchdog ([capture-webos](../../crates/adapters/capture-webos/src/source.rs)).
- Process options go on the command line, run-time settings in the settings
  file.
- Rust is the source of truth for every type that crosses a boundary. The web
  portal, the TV app, the acceptance runner and any other consumer generate
  their types from Rust; never hand-write a copy. After a settings, state or
  route change, run `cargo xtask codegen` (`--check` fails on drift) and update
  the [portal contract](../../crates/surfaces/web-portal/HTTP-CONTRACT.md).
- The same holds across C and C++: generate Rust bindings from a library's
  headers (bindgen, as in `webos-luna-sys`) and C headers from Rust (cbindgen);
  never hand-write FFI declarations.
- Change callers, fixtures and docs together, and test the changed behaviour.

## Checks and hardware

- `cargo xtask check` before every PR. It checks the Rust code for the
  platform it runs on; `--with-docker` also checks Linux from macOS. CI checks
  both platforms.
- Never symlink `frontend/node_modules` between checkouts: `cargo xtask`
  reinstalls the packages through the link.
- TV tests run under the isolated
  [probe identity](../../crates/hosts/webos-service/src/identity.rs) with a
  private directory, timeouts and cleanup. Builds do not deploy. Never overwrite the TV's system partitions
  (kernel, rootfs, tvservice): it bricks the TV.

## Documentation

Keep Markdown minimal: getting started, commands, and decisions with their
reason. Link to the code instead of describing it; a page that must change
whenever the code changes is too detailed. Each topic has one home.

- [Users](../users/README.md): task-first steps to working lights.
- [Developers](README.md): architecture, commands and contracts.
- [Research](../../research/README.md): experiments and measurements.

Plain language, British spelling in prose ("colour"), code identifiers as they
are. Say when a step is unverified on hardware; never claim a test that did not
run or invent versions, URLs or features. Link only committed files, never
`work/` or build output, and keep public paths and anchors working:
`cargo xtask check scripts` and [CI](../../.github/workflows/documentation.yml)
check the links.
