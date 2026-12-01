# LG TV

The Prysm app (`io.github.ericschaal.prysm`) captures the picture of a rooted LG webOS TV.
It comes in two packages; installing one replaces the other.

| Package | The TV… | You also need |
| --- | --- | --- |
| **Full** | captures, works out the colours, drives WLED and serves the web portal | WLED |
| **Slim** | captures and sends the picture to Prysm on a computer, which drives WLED | A computer running Prysm ([Debian](debian.md), [Docker](docker.md) or [TrueNAS](truenas.md)), WLED |

Choose **full** if you do not want another computer. Choose **slim** if you
already run Prysm on a computer or NAS.

> The full package has been tested on a rooted LG TV with WLED. Cold boot
> and recovery from a hung capture still need hardware verification.

## Before you start

You need:

- An LG webOS TV [rooted](https://www.webosbrew.org/rooting/) with the
  Homebrew Channel, root execution, and SSH access as `root`.
- A computer with a checkout of this repository, for the install helper.
- WLED on the same network.

> **Safety.** Prysm only installs its own app and service files. Never
> overwrite the TV's system partitions (kernel, rootfs, tvservice) while
> following these or any other instructions. A mistake there can make the TV
> unusable.

If the older **Prysm Capture** app (`io.prysm.capture`) is installed, remove
it first: in that app choose **Service options → Remove service setup… →
Remove setup**, then uninstall the app. Prysm 1.x does not detect or migrate
it. Stop PicCap or any other capture app too.

## 1. Install

Download `io.github.ericschaal.prysm-full_VERSION_all.ipk` or `io.github.ericschaal.prysm-slim_VERSION_all.ipk`
from a `v1.*` [release](https://github.com/ericschaal/prysm/releases), or
[build it](../developers/packaging.md#webos). From the repository root,
install it over SSH (replace `TV` with the TV's address; `--dry-run` only
prints the steps):

```sh
packaging/webos/install-ipk.sh root@TV path/to/io.github.ericschaal.prysm-full_VERSION_all.ipk
```

The helper copies the package to the TV, stops a running Prysm gracefully,
installs the package through the TV's install service and runs the service
setup. Your preferences and settings survive the update. `ares-install` does not work on webOS 10
("Unable to exec"); use the helper.

After every install or update the service must be set up again; the helper
does this. If you installed another way, open **Prysm** on the TV and choose
**Set up service**.

**Updating from a 1.0.0 release candidate:** those installed as the app
`io.prysm.tv`; 1.0 is a different app, `io.github.ericschaal.prysm`, so
installing it does not replace the old one. Remove the old one first:

1. In the old app, choose **Service options → Remove service setup… →
   Remove setup**.
2. Uninstall the old app from the TV.
3. Install 1.0 as above.

1.0 starts without the old preferences and settings: enter the computer's
address (slim package) or set the lights up again in the portal (full
package). The old files stay in `/var/lib/io.prysm.tv/` until you delete
that directory over SSH. [Upgrade to 1.0.0](upgrading.md#tv-from-rc1) lists
what else changed.

<a id="processing-on-this-tv-experimental"></a>

## 2a. Full package: the TV drives the lights

1. Open **Prysm** on the TV. If it says **Prysm needs setting up**, choose
   **Set up service**.
2. The TV shows the address of its web portal and a QR code. Open it on your
   phone or computer and run the [setup wizard](configuration.md). The video
   source is **This TV**. Under **Size and rate**, **Balanced** is right for
   most setups; **Smooth** updates the lights twice as often and is more work
   for the TV. **Include TV menus** decides whether on-screen menus light the
   LEDs.
3. Play video. Under **Your lights**, press **Power** if the lights are off,
   then press **Down** to reach the modes. Use **Left** or **Right** to choose
   **Screen sync** and press **OK**. You can also select Screen sync in the portal.

Putting the TV in standby while Screen sync is on turns the lights off. When you
wake the TV, Screen sync resumes as soon as capture and WLED are ready. If WLED is receiving another stream, Prysm shows **Live
stream detected** and leaves it alone. A WLED override also keeps WLED in
control. If you turned Prysm off before standby, the lights stay off.

On a cold boot or after a package update, Prysm checks WLED. If the lights are
off, they stay off. Press **Power** to resume the remembered mode. A WLED live override makes **Effects** the remembered mode
and leaves WLED in control.

With the lights on and no override, an existing stream appears as **Live
stream detected**. Prysm leaves it alone until you choose a mode. If WLED
is idle, Prysm resumes the remembered mode when the required devices are
ready. If WLED hasn’t answered yet, Prysm waits.

The portal stays available while the TV is awake, also with the lights off or
the app closed. On the TV, the portal also accepts requests from pages that
have no origin, as the TV app does; any website can embed such a page, so
keep the TV on a trusted network.

## 2b. Slim package: the TV sends the picture

<a id="slim-package-the-tv-sends-the-picture"></a>

1. On the computer, start Prysm with `--allow-origin null`, so the TV app may
   use its portal ([Debian](debian.md#manage-the-service),
   [Docker](docker.md#receive-the-picture-from-a-tv-slim-package),
   [TrueNAS](truenas.md)). Without this option the TV app says how to allow it.
2. In the computer's portal, choose the video source
   **LG TV on your network**. Keep **Compressed by the TV's video chip
   (recommended)** and, under **Size and rate**, **Efficient** (320 × 180 at
   30 fps) to start. Until the TV has tried to send its picture (steps 3
   and 4), the portal says **The TV isn't connected** and keeps the size and
   rate as they are; afterwards choose **Try again** there (or reload the
   page), and it offers only what the TV sends that way.
   The video chip sends at most 30 fps, so **Smooth** (60 fps) appears only
   with **Compressed by the TV's processor** or **Uncompressed**, where the
   TV offers them.
3. On the TV, open **Prysm**. Set **Prysm address** to the computer's portal,
   for example `192.168.1.20` (the port 8787 is added for you), and choose
   **Use this address**; it is saved at once. The TV sends its picture to that
   same address; nothing else needs to be reachable.
4. On the TV, turn on **Power**, then choose **Screen sync**. Slim connects to
   the computer automatically. Power resumes your last mode on the next press.

Behind an HTTPS reverse proxy, give the TV the proxy's address, such as
`https://prysm.example.com`: the picture then travels encrypted. The proxy
must pass WebSockets on `/api/v1/capture/stream` and must not put that path
behind a login, which the TV cannot do. The computer's LAN address is the
lowest-delay choice. The portal itself works through the proxy when the
proxy forwards the browser's `Host` header (Caddy and Traefik do; nginx with
`proxy_set_header Host $host`); a proxy that rewrites it needs Prysm started
with `--allow-origin https://prysm.example.com` as well.

Once connected, the TV captures while the computer requests frames for Screen
sync. Switching to Effects or turning the lights off releases capture. Picture size, rate, menus and encoding are set in the
computer's portal, which sends them to the TV on each connection.

If the TV cannot encode the stream, Screen sync stops with the reason. Choose
**Software H.264** or **Uncompressed** under **Settings → Video source** in
the portal. Uncompressed needs about ten times the network.

## Daily use

- Closing the app leaves the service running. On Back, the app asks before
  closing.
- **Start with TV** starts Screen sync (full) or capture (slim) when the TV
  turns on. OK switches it on or off and it is saved at once. Turn it on only
  after you have tested standby, wake and a cold boot.
- If Full asks you to **Restart the TV**, restart it with the TV remote. The lighting controls become available when the service recovers. In Slim, a capture failure affects **Screen sync**. You can still turn the lights off or use **WLED effects**.
- **Service options** has **Set up or repair service**, **View diagnostics**
  and **Remove service setup…**.
- [Calibrate colours](calibration.md) from the app.

TVs older than webOS 5 can run capture, but the app cannot control a portal;
use the portal on a phone or computer instead.

For problems, see [troubleshooting](troubleshooting.md#lg-tv).

## Remove

1. In the app: **Service options → Remove service setup… → Remove setup**.
   Capture stops and the service registration and autostart are removed.
2. Then uninstall the app.

Settings in `/var/lib/io.github.ericschaal.prysm` on the TV stay. Removing the app first can
leave the service registered, because the package has no removal script.
