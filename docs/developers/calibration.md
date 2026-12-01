# Calibration

Calibrating uses two small pieces, not a session:

- **Calibrations** are ordinary settings: `processing.calibrations` (at most
  32) and `processing.active_calibration`, saved through `PUT /api/v1/settings` and
  applied at the next frame. The correction maths is in `prysm-core`
  ([correction.rs](../../crates/engine/core/src/correction.rs)) and runs
  after colour boost and the dark-scene glow, before brightness, for the LEDs
  and the preview alike: a midtone curve on the shared peak, then one 3x3
  matrix in linear light, white balance times the primaries' matrix. Each
  primary's `hue` and `strength` mix other LED channels into its column;
  every row is then scaled to sum to 1, so white and greys never move and
  the steps are independent.
- **The pattern** the TV shows is engine state beside the target:
  `PUT /api/v1/calibration` with `{ pattern, uncorrected }`, cleared by
  `DELETE`. It needs Screen sync on (`409 needs_screen_sync` otherwise) and never
  starts it. While set, the processor runs without smoothing, and without the
  active calibration when `uncorrected` is true. It clears when the target leaves
  Screen sync, at shutdown, and 10 minutes after the last `PUT`.

There are no tokens, leases or locks. The TV app and the phone both follow
`State.calibration` on the state stream. Patterns and rules:
[portal contract](../../crates/surfaces/web-portal/HTTP-CONTRACT.md#calibration).

## Flow

1. The TV app (either package) turns Screen sync on and shows a QR code of
   `<portal>/#/calibrate`: its own portal (full) or the desktop portal (slim).
2. The phone wizard ([calibrate.tsx](../../frontend/packages/web-portal/calibrate.tsx),
   screens in [calibrate-wizard.ts](../../frontend/packages/web-portal/calibrate-wizard.ts))
   creates a draft calibration, makes it active, sets one pattern per step and
   saves slider changes live: white, red, green, blue, then checks that link
   back to the colours they are made of, and a review. Finish names it;
   Cancel deletes it and restores the previous one.
3. The TV plays the chosen pattern full screen from bundled H.264 fragments
   through Media Source Extensions ([patterns.ts](../../frontend/packages/tv-ui/patterns.ts)).
   The gray pattern already plays under the QR code, so the video pipeline
   and capture run before the first pattern. Back on the TV (or hiding the
   app) sends `DELETE` and leaves the lights on. Without MSE support for the
   fragments' codec, or while the lights do not follow this TV's picture,
   the TV's Calibrate colours row is disabled with the reason.

This is visual matching, not optical measurement.

## Checks

```sh
npm --prefix frontend run bundle && npm --prefix frontend test
npm --prefix frontend run dev:webos   # /demo.html also plays the phone's part
```

*Not yet verified on hardware:* pattern playback and colour matching on a TV.
