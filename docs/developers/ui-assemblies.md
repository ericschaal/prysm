# UI and host assemblies

The webOS application always has a TV UI. The embedded-processing composition
also serves the browser portal. The capture-only TV composition has no local
engine, output or portal.

On the TV, Luna belongs to the supervisor (`prysm-webos-service`, Luna
`io.github.ericschaal.prysm.service`, both packages), not to the workers: it owns power and
video, the TV preferences and the worker process, and the TV UI calls it for
state, preferences and enable/disable ([Luna API](webos.md#luna-api),
generated types `@prysm/contracts/luna`). The workers talk only to the
supervisor over stdio and have no Luna surface.

| Composition | TV UI talks to | Browser portal | Processing |
| --- | --- | --- | --- |
| `prysm-headless`, `prysm-tui` | — (`prysm-tui` adds the terminal surface) | `WebPortal` surface | Local engine |
| `prysm-webos` worker | supervisor over Luna; its own portal over HTTP for settings | `WebPortal` surface | Local engine |
| `prysm-webos-slim` worker (a `Forwarder`) | supervisor over Luna; the remote headless portal over HTTP | None on the TV | Remote engine |

On the Rust side every UI is a runtime surface over one `EngineHandle`; see the
[architecture](architecture.md#adapters-surfaces-and-hosts) and the
[portal HTTP contract](../../crates/surfaces/web-portal/HTTP-CONTRACT.md).

## Frontend wiring

```mermaid
flowchart LR
    Browser[Browser portal UI] --> HTTP[HTTP client] --> Portal[WebPortal surface]
    TV[TV UI, both packages] --> Luna[Luna client] --> Supervisor[prysm-webos-service]
    Supervisor -->|stdio| Worker[prysm-webos or prysm-webos-slim]
    TV -->|HTTP client: own portal| Portal
    Portal --> Engine
    TV -->|slim: HTTP client with baseUrl| Remote[Remote WebPortal]
```

- [Desktop browser host](../../frontend/hosts/headless/web-portal/app.tsx), shared by
  `prysm-headless` and `prysm-tui`: the shared portal with the desktop
  capture and output kinds (`@prysm/contracts/host-desktop`).
- [webOS browser host](../../frontend/hosts/webos/web-portal/app.tsx): the
  shared portal with the `webos` capture and `wled` output
  (`@prysm/contracts/host-webos`).
- [Embedded TV](../../frontend/hosts/webos/tv-ui/main.tsx) and
  [capture-only TV](../../frontend/hosts/webos-slim/tv-ui/main.tsx): the shared
  [TV UI](../../frontend/packages/tv-ui/app.tsx) with the supervisor's
  [Luna client](../../frontend/packages/webos-platform/index.ts) and an HTTP
  client for the Prysm that drives the lights. Full: the TV's own portal
  over loopback. Slim: `preferences.prysm_address`, the computer's portal,
  which must allow the app's origin (`--allow-origin null`; a `file://` app
  sends `Origin: null`). `demo.html` in each host folder runs the same UI on
  in-memory fakes (`npm run dev:webos`, then `/demo.html`); production
  builds load only `index.html`.

[application-client](../../frontend/packages/application-client/index.ts) is the
transport-independent port: `observe` (a stream of whole states), `setTarget`
and `replaceSettings(expected, settings)`, each resolving with the engine's own
result or rejecting with a typed `Failure`. The
[HTTP client](../../frontend/packages/application-client/http.ts) implements it
for the page's own portal or, with a `baseUrl`, a remote one that allows the
page's origin ([portal access](../../crates/surfaces/web-portal/HTTP-CONTRACT.md#access)).
[application-state](../../frontend/STATE.md) holds the latest state and command
feedback in one RTK store per frontend.

The [shared portal](../../frontend/packages/web-portal/portal.tsx) is
described page by page in the [frontend README](../../frontend/README.md). A
host registers each settings section's kinds as an `AdapterUis` map, which
is exhaustive over the host's generated union. Saves copy the latest
observed settings and replace one section, so unknown fields are kept; a
section changed elsewhere is reloaded instead of overwritten
([saving settings](../../frontend/README.md#saving-settings)). UI teardown
releases the state stream only; it never turns lighting off.

## Build and inspect

```sh
npm --prefix frontend ci
cargo xtask codegen --check
npm --prefix frontend run bundle
npm --prefix frontend test
npm --prefix frontend run dev:webos
```

The build creates `dist/headless/web-portal` (both desktop hosts), `dist/webos/web-portal`,
`dist/webos/tv-ui` and `dist/webos-slim/tv-ui`. Browser bundles also produce a
Rust `assets.rs` list for `WebPortal`: the script and stylesheet are named by
their content, so browsers may keep them for good, and are embedded
gzip-compressed (the build fails over the size budget in
`scripts/build.mjs`). `theme.js` runs before the page is drawn, so a theme
chosen in the browser never flashes the other one first. TV bundles are
`index.html` plus `assets/` (one classic deferred script with Chromium 53
syntax and one stylesheet, relative URLs for `file://`). The Luna path needs
nothing newer; controlling a portal over HTTP needs `AbortController` and
streamed `fetch` bodies (webOS 5+), and older TVs are told to use the portal on
another device.

TV calibration (both packages): see [calibration](calibration.md).
