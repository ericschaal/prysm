import { PrismMark } from '@prysm/application-react/icons';
/**
 * The TV app of both packages. The supervisor (Luna) owns capture on this TV;
 * the lights belong to a Prysm reached over HTTP: the full package's own
 * portal, or the computer the slim package forwards to.
 */
import {
  useEffect,
  useEffectEvent,
  useSyncExternalStore,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import {
  fullPortal,
  problemOf,
  type LightingTarget,
  type Flavor,
  type State,
  type TvService,
} from '@prysm/webos-platform';
import { failureOf, plainFailure } from '@prysm/application-client';
import { CalibrationScreen, QrCode } from './calibration';
import { Dialogs } from './dialogs';
import { localPortal, shown } from './preferences';
import { qrCode } from './qr';
import { useRemoteNavigation } from './navigation';
import { msePatternPlayer, type PatternPlayer } from './patterns';
import { modeRoute } from './modes';
import { LightingCard } from './portal';
import {
  checkPortal,
  usePortal,
  type PortalOptions,
  type PortalView,
} from './portal-connection';
import { screenLayout } from './screen';
import { useTvService } from './service';
import {
  actionOf,
  cardStatus,
  needsServiceSetup,
  portalReading,
} from './status';
import './tv.css';

export interface TvAppProps {
  /** The package this bundle belongs to. */
  flavor: Flavor;
  service: TvService;
  portal: PortalOptions;
  /** Close the app (after the user confirmed). Lighting is left as it is. */
  onExit: () => void;
  /** Plays the calibration patterns; default: the TV's MSE player. */
  patterns?: PatternPlayer;
}

/** Set by `pagehide`, which comes before `document.hidden` says so. */
let pageHidden = false;
const pageShown = () => !document.hidden && !pageHidden;

function watchVisibility(changed: () => void) {
  const hide = () => {
    pageHidden = true;
    changed();
  };
  const show = () => {
    pageHidden = false;
    changed();
  };
  document.addEventListener('visibilitychange', show);
  window.addEventListener('pagehide', hide);
  window.addEventListener('pageshow', show);
  // The TV can show the page with no visibility event; focus still arrives.
  window.addEventListener('focus', show);
  return () => {
    document.removeEventListener('visibilitychange', show);
    window.removeEventListener('pagehide', hide);
    window.removeEventListener('pageshow', show);
    window.removeEventListener('focus', show);
  };
}

/**
 * Visible pages hold the subscriptions; hidden ones release them. The TV
 * starts the page hidden and may show it before any listener is attached,
 * so the present state is read, not only later events: React reads it again
 * once subscribed. Missing that left the app on "Connecting…" for ever.
 */
function useVisible() {
  return useSyncExternalStore(watchVisibility, pageShown);
}

/** The warning when no portal that allows this app answers at a saved address. */
function addressWarning(reach: 'refused' | 'unreachable') {
  return reach === 'refused'
    ? 'Saved. Prysm answers there but doesn’t take commands from the TV; capture still works. The TV guide shows how to allow it.'
    : 'Saved. No Prysm answers at that address yet. Check that Prysm is running and the address is right.';
}

/**
 * Why the lights cannot be calibrated from this TV's picture, or `null`.
 * `tv` is the supervisor's state; `address` the slim package's Prysm address.
 */
function calibrationBlocker(
  flavor: Flavor,
  player: PatternPlayer,
  portal: PortalView,
  tv: State | null,
  address: string | null,
): string | null {
  if (!player.supported || !portal.supported) return 'Needs a newer TV';
  if (!tv) return 'Waiting for Prysm';
  if (flavor === 'slim' && !address) return 'Add the address first';
  const { snapshot } = portal;
  if (!snapshot) return 'Waiting for Prysm';
  if (!snapshot.settings.capture || !snapshot.settings.output)
    return 'Set up lights first';
  if (flavor === 'slim' && snapshot.settings.capture.kind !== 'remote')
    return 'Uses another picture';
  return null;
}

export function TvApp({
  flavor,
  service,
  portal: portalOptions,
  onExit,
  patterns = msePatternPlayer,
}: TvAppProps) {
  /** The portal address while the calibration screen is open. */
  const [calibrating, setCalibrating] = useState<string | null>(null);
  const visible = useVisible();
  const tv = useTvService(service, visible);
  const [starting, setStarting] = useState(false);
  const refocusRef = useRef(false);
  const rootRef = useRef<HTMLElement>(null);
  const slim = flavor === 'slim';
  const { state, draft, link } = tv;
  const connecting = link.status === 'connecting';
  // The full package's portal on this TV, as its worker reports it.
  const ownPortal = state && fullPortal(state);
  const baseUrl = slim ? draft.prysm_address : localPortal(ownPortal);
  // Its own connection: a lost TV service subscription does not end it.
  const portal = usePortal(baseUrl, portalOptions, visible);
  const { snapshot } = portal;
  const nav = useRemoteNavigation({
    root: rootRef,
    onExitRequest: () =>
      calibrating ? leaveCalibration() : nav.openDialog('exit'),
    // Focus is placed once the screen has its controls: the service has
    // answered, and so has the portal (or it failed, or there is none).
    settled:
      !connecting &&
      (!portal.runtime || !!snapshot || !!portal.connection?.error),
  });
  // Capture, lights and the slim stream encoding are set up only in this
  // portal, never in this UI.
  const portalAddress = slim ? draft.prysm_address : ownPortal;
  const route = modeRoute(link);
  // Derived on every render; none of it is kept.
  const reading = snapshot ? portalReading(snapshot) : null;
  const status = cardStatus({ flavor, link, draft, portal: reading });
  const { setupFirst, portalPanel } = screenLayout(status, {
    slim,
    answered: !!state,
    portalAddress,
  });
  const portalQr = useMemo(
    () => (portalAddress ? qrCode(portalAddress) : null),
    [portalAddress],
  );

  const { say } = tv;
  /** The newest address check; an older one's answer no longer decides. */
  const checkRef = useRef(0);

  /**
   * Save a Prysm address (slim) and check it: a warning replaces the notice
   * when no portal that allows this app answers there.
   */
  async function setPrysmAddress(address: string | null) {
    checkRef.current += 1;
    const check = checkRef.current;
    const saved = await tv.set({ prysm_address: address });
    if (saved && address) {
      void checkPortal(address, portalOptions).then((reach) => {
        if (reach !== 'ok' && check === checkRef.current)
          say(addressWarning(reach), true);
      });
    }
    return saved;
  }

  function primary() {
    switch (actionOf(status)) {
      case 'setup':
        return void tv.setup();
      case 'retry':
        return void tv.retry();
      case 'address':
        return nav.openDialog('prysm-address');
    }
  }

  async function setLightingTarget(target: LightingTarget) {
    if (
      target === 'screen_sync' &&
      slim &&
      snapshot?.settings.capture?.kind === 'remote' &&
      state?.flavor === 'slim' &&
      !state.enabled &&
      !problemOf(state)
    ) {
      if (!(await tv.startStreaming())) return false;
    }
    await portal.setTarget(target);
    return true;
  }

  /** Screen sync on (calibration needs it), then the calibration screen. */
  async function startCalibration() {
    setStarting(true);
    try {
      if (
        snapshot?.target !== 'screen_sync' ||
        (state?.flavor === 'slim' && !state.enabled)
      ) {
        if (!(await setLightingTarget('screen_sync'))) return;
      }
      if (pageShown()) setCalibrating(portalAddress);
    } catch (reason) {
      tv.say(
        plainFailure(failureOf(reason), 'screen_sync', 'WLED effects'),
        true,
      );
    } finally {
      setStarting(false);
    }
  }
  /** Back, or the app hidden: the pattern ends; lighting stays as it is. */
  function leaveCalibration() {
    setCalibrating(null);
    refocusRef.current = true;
    // Best effort: the engine also ends calibration 10 minutes after the last pattern.
    portal.endCalibration().catch(() => {});
  }
  const hidden = useEffectEvent(() => {
    if (calibrating) leaveCalibration();
  });
  useEffect(() => {
    let shown = pageShown();
    return watchVisibility(() => {
      const now = pageShown();
      if (shown && !now) hidden();
      shown = now;
    });
  }, []);
  useLayoutEffect(() => {
    if (calibrating || !refocusRef.current) return;
    refocusRef.current = false;
    document.getElementById('calibrate')?.focus();
  });
  const blocker = needsServiceSetup(status)
    ? 'Set up the service first'
    : calibrationBlocker(flavor, patterns, portal, state, draft.prysm_address);

  // A change applies at once; while one is sent the others wait (the
  // service runs one command at a time), but nothing dims for it.
  const disabled = link.status !== 'live' && link.status !== 'lost';

  if (calibrating)
    return (
      <CalibrationScreen
        root={rootRef}
        player={patterns}
        pattern={portal.snapshot?.calibration?.pattern}
        address={calibrating}
      />
    );
  return (
    // The handlers only follow pointer and focus to support remote navigation.
    <div className="tv" onMouseOver={nav.onMouseOver} onFocus={nav.onFocus}>
      <main id="app" ref={rootRef} aria-hidden={nav.dialog ? true : undefined}>
        <header className="header">
          <PrismMark />
          <span className="brand">
            prysm<span className="brand-dot">.</span>
          </span>
          <span className="brand-sub">Ambient light</span>
        </header>
        <div className="layout">
          <div className="column" data-column="status">
            <LightingCard
              flavor={flavor}
              portal={portal}
              lighting={reading?.lighting}
              status={status}
              changing={tv.changing}
              onPrimary={primary}
              connecting={connecting}
              route={route}
              request={(target) =>
                route === 'service' || target === 'remembered'
                  ? tv.choose(target)
                  : setLightingTarget(target)
              }
            >
              {setupFirst && portalAddress ? (
                <section className="setup-lights" id="portal-address">
                  {portalQr ? (
                    <QrCode modules={portalQr} className="setup-qr" />
                  ) : null}
                  <p className="setup-text">
                    <span className="setup-step">
                      Scan this code with your phone.
                    </span>
                    <code id="portal-address-text">{shown(portalAddress)}</code>
                    Or type this address in a browser.
                  </p>
                </section>
              ) : null}
            </LightingCard>
          </div>
          <div className="column" data-column="settings">
            <section className="settings" aria-labelledby="settings-title">
              <h2 id="settings-title" className="section-label">
                Settings
              </h2>
              <div className="setting-list">
                {slim ? (
                  <SettingRow
                    id="prysm-address"
                    label="Prysm address"
                    value={
                      draft.prysm_address ? shown(draft.prysm_address) : 'Add'
                    }
                    disabled={disabled}
                    open={() => nav.openDialog('prysm-address')}
                  />
                ) : null}
                <SwitchRow
                  id="autostart"
                  label="Start with TV"
                  checked={draft.autostart}
                  disabled={disabled}
                  toggle={() => void tv.set({ autostart: !draft.autostart })}
                />
                <SettingRow
                  id="calibrate"
                  label="Calibrate colours"
                  value={
                    blocker ??
                    (starting ? 'Starting screen sync…' : 'With your phone')
                  }
                  disabled={!!blocker || starting}
                  open={() => void startCalibration()}
                />
                <SettingRow
                  id="service-options"
                  label="Service options"
                  value=""
                  disabled={false}
                  open={() => nav.openDialog('service')}
                />
              </div>
            </section>
            {portalPanel ? (
              <section
                className={`portal-address${portalAddress ? '' : ' empty'}`}
                id="portal-address"
              >
                <QrCode modules={portalQr} className="portal-qr" />
                <p className="portal-text">
                  <span className="section-label">Web portal</span>
                  <code id="portal-address-text">
                    {portalAddress ? shown(portalAddress) : '\u00a0'}
                  </code>
                  Open on your phone to adjust your lights.
                </p>
              </section>
            ) : null}
          </div>
        </div>
        <footer className="key-help">
          <span>
            <b>↑ ↓ ← →</b> Move
          </span>
          <span>
            <b>OK</b> Choose
          </span>
          <span>
            <b>Back</b> Close
          </span>
          <p
            id="notice"
            className={`notice${tv.error ? ' error' : ''}`}
            role={tv.error ? 'alert' : 'status'}
            aria-live="polite"
          >
            {tv.notice}
          </p>
        </footer>
      </main>
      {nav.dialog ? (
        <Dialogs
          key={nav.dialog}
          dialog={nav.dialog}
          modal={nav.modal}
          tv={tv}
          slim={slim}
          setPrysmAddress={setPrysmAddress}
          closeDialog={nav.closeDialog}
          openDialog={nav.openDialog}
          dismiss={nav.dismiss}
          onExit={onExit}
        />
      ) : null}
    </div>
  );
}

/**
 * A row that opens something (a dialog or the calibration screen): label,
 * its current value, and a chevron, the promise of another screen.
 */
function SettingRow({
  id,
  label,
  value,
  disabled,
  open,
}: {
  id: string;
  label: string;
  value: string;
  disabled: boolean;
  open: () => void;
}) {
  return (
    <button
      id={id}
      type="button"
      className="setting"
      aria-haspopup={id === 'calibrate' ? undefined : 'dialog'}
      disabled={disabled}
      onClick={open}
    >
      <span className="setting-label">{label}</span>
      <span id={`${id}-value`} className="setting-value">
        {value}
      </span>
      <span className="chevron" aria-hidden="true" />
    </button>
  );
}

/** An on/off row: OK flips it and it applies at once; no other screen. */
function SwitchRow({
  id,
  label,
  checked,
  disabled,
  toggle,
}: {
  id: string;
  label: string;
  checked: boolean;
  disabled: boolean;
  toggle: () => void;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      className="setting"
      disabled={disabled}
      onClick={toggle}
    >
      <span className="setting-label">{label}</span>
      <span id={`${id}-value`} className="setting-value">
        {checked ? 'On' : 'Off'}
      </span>
      <span className="switch" aria-hidden="true" />
    </button>
  );
}
