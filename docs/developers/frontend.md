# Frontend development

`frontend` is one npm workspace (Node.js 24+) with four bundles: the
desktop portal (served by `prysm-headless` and `prysm-tui`), the TV's own
portal (full package), and the TV app for each package. The Rust hosts embed
the browser bundles at compile time
([`prysm_host::assets`](../../crates/hosts/common/src/assets.rs)); a debug build
without them serves a "not built" page and a release build fails. The TV
bundles go into the IPKs. `cargo xtask check frontend` runs this workspace's
checks as CI's `frontend` job does.
Reference: [frontend README](../../frontend/README.md) (screens, saving
rules, limits), [UI and host assemblies](ui-assemblies.md) and, for the
generated API types, [contracts](contracts.md).

## Portal with hot reload

Start a host, then the dev server in a second terminal:

```sh
npm --prefix frontend ci
npm --prefix frontend run bundle
cargo run -p prysm-tui -- crates/hosts/tui/settings.example.json
```

```sh
npm --prefix frontend run dev:headless
```

The dev server forwards `/api` to `http://127.0.0.1:8787`, or to the Prysm
named by `PRYSM`. Use disposable settings: capture and WLED are real unless the
settings use the `null` output.

## Reading the state

The portal page and the TV app may be older than the Prysm or TV service
they talk to, so they read what they are sent as
[wire messages](decisions/2026-11-22-strict-settings-tolerant-wire.md): the
structure is checked, and a value newer than the page in a known field has
one reading, never off or stopped
([decision](decisions/2026-11-22-open-response-enums.md); the readings:
[HTTP](../../crates/surfaces/web-portal/HTTP-CONTRACT.md#values-that-may-grow),
[Luna](webos.md#luna-api)). The readers are
`readState` in [application-client](../../frontend/packages/application-client/http.ts)
and in [webos-platform](../../frontend/packages/webos-platform/index.ts);
their rules are in `frontend/scripts/*-reading.mjs`. Anything else malformed
ends the stream or the reply, except a saved `capture` or `output` section
that does not validate: the portal reads it with `readSection`
([adapters.ts](../../frontend/packages/web-portal/adapters.ts)) before it
reaches an editor.

What the lights are doing is decided once, by `lightingSituation` in
[application-client](../../frontend/packages/application-client/index.ts),
from the target and the session, and `describeSituation` gives its words;
every page reads that one situation. The TV app's status card is derived
during render, with no state of its own, in
[`tv-ui/status/`](../../frontend/packages/tv-ui/status/index.ts): one flat
list of rules per package, the first that applies decides, and the view
branches on the status's kind, never on its text.

Saves of the processing section never overlap and are moved onto newer
settings when refused as stale (`useLiveProcessing`,
[saving settings](../../frontend/README.md#saving-settings)). The Calibrate
page is one reducer, tested as a table
([calibrate-wizard.ts](../../frontend/packages/web-portal/calibrate-wizard.ts)).

## webOS TV app

```sh
npm --prefix frontend run dev:webos        # full package's TV app
npm --prefix frontend run dev:webos-slim   # slim package's TV app
```

Open `/demo.html` on the dev server. It runs the TV app on an in-memory
supervisor and portal and never contacts a TV; selects at the bottom right
switch the supervisor's states. `dev:webos-portal` serves the TV's portal
against a running TV (`PRYSM=http://TV_IP:8787`).

TV bundles target Chromium 53 (one classic script, relative URLs for
`file://`). Controlling a portal over HTTP needs webOS 5 or newer. Real webOS
browsers and remote-control navigation have not yet been verified on a TV.

## Tests and formatting

```sh
npm --prefix frontend run typecheck
npm --prefix frontend run bundle     # frontend/dist; the TV tests read it
npm --prefix frontend test           # contract and DOM tests
npm --prefix frontend run lint
npm --prefix frontend run format:check
npm --prefix frontend run format     # rewrite with Prettier
```

The DOM tests use jsdom. `npm test` bundles each `tests/*.test.jsx` on its
own ([tests/vite.config.mjs](../../frontend/tests/vite.config.mjs)) and runs
each file in its own process;
[tests/watchdog.js](../../frontend/tests/watchdog.js) kills a file that
hangs or grows too large, so that file fails and the others still run.
Assertions about elements pass `assert` a boolean, through `assertFocused`
and `assertSame` in [tests/dom.jsx](../../frontend/tests/dom.jsx): a failed
`assert.equal` prints its values in full, and a DOM node in full is the
whole document. Mobile browsers (iOS Safari, Firefox) have not been checked
against the portal.

## End-to-end tests

`frontend/e2e/` drives the portal in Chromium and WebKit with
[Playwright](https://playwright.dev/). Each test starts its own
`prysm-headless` on an ephemeral loopback port with a temporary settings
file, and may start stand-ins: `prysm-capture-remote`'s `test_sender`
example for the TV's slim worker, and `prysm-headless`'s `fake_devices`
example for video devices that discovery finds and that never capture.
Nothing leaves loopback.

```sh
cargo build -p prysm-headless
cargo build -p prysm-headless --example fake_devices
cargo build -p prysm-capture-remote --example test_sender
npm --prefix frontend run e2e:install   # Chromium and WebKit, once per Playwright version
npm --prefix frontend run e2e           # Chromium and WebKit; add -- --headed, -- -g brightness
```

One engine, or Firefox (installed with `npx playwright install firefox`), from
`frontend`: `npx playwright test -c e2e --project firefox`.

The binaries embed the portal bundle at compile time: rebuild the frontend,
then `prysm-headless` and `fake_devices`, before testing a frontend change;
the suite stops at once if either serves another bundle than `dist`. The
tests take the debug builds from `$CARGO_TARGET_DIR` (default `target`), or
`PRYSM_HEADLESS_BIN`, `PRYSM_FAKE_DEVICES_BIN` and `PRYSM_TEST_SENDER_BIN`.
Results, traces and videos go to `frontend/.e2e/`. Find elements as a user
does, by role and accessible name, not by class names.

Playwright's WebKit is not Safari, but it shares Safari's engine bugs: the
brightness drag fails in it when the slider captures the pointer
([WebKit bug 219636](https://bugs.webkit.org/show_bug.cgi?id=219636)), which
Chromium never showed. Touch drags and iOS are not covered: see
[manual browser checks](#manual-browser-checks).

CI runs Chromium and WebKit on Linux for every push (`e2e` in
[ci.yml](../../.github/workflows/ci.yml)), and WebKit and Firefox on macOS
every night (`e2e-nightly.yml`).

### TV app

`frontend/e2e-tv/` drives the TV app of both packages against the in-memory
demo, with pointer tests in Chromium and WebKit and a remote-key suite in
Chromium at 1920 × 1080: focus always visible and inside the safe area,
every control reachable with the arrows, Back closing one level, controls
at least `--hit` (78 px) and text at least 20 px, and whole journeys.

```sh
npm --prefix frontend run e2e:install   # once per Playwright version
npm --prefix frontend run e2e:tv        # add -- --headed, -- -g "first run"
```

Limits: desktop Chromium is not the TV's browser (webOS 4 runs Chromium 53),
fonts and rendering differ from the TV's, the service is the demo's fake
supervisor rather than Luna, the portal is an in-memory fake, and text entry
fills the field instead of using the TV's on-screen keyboard. Remote
navigation on a real TV still needs a manual check.

The system behind the portal (the TV stream over `ws://` and `wss://`, a fake
WLED on 127.0.0.1, settings files across restarts) is tested without a
browser in [`crates/hosts/headless/tests/system.rs`](../../crates/hosts/headless/tests/system.rs).

### Manual browser checks

Before a release, and after changing a control's pointer or touch handling,
on an iPhone (Safari) and on a Mac (Safari), against a Prysm on the LAN:

- [ ] Home: Power turns screen sync on and off; the state words follow.
- [ ] Home: drag the brightness thumb with a finger (iPhone) and the mouse
      (Mac); the lights follow while dragging and the value stays after
      letting go, also when the finger leaves the slider.
- [ ] Home: tap the brightness track; the thumb jumps there and stays.
- [ ] A failed start (unplug the source or stop the TV): the problem shows,
      Try again works, and changing brightness does not leave the card busy.
- [ ] Setup: complete the wizard once with the on-screen keyboard; nothing is
      hidden behind it.
- [ ] Settings: change a value, reload, and it is still there.
- [ ] Rotate the phone on Home and in Settings: nothing is cut off.

Note the device, iOS or macOS version and Prysm version with the result.
