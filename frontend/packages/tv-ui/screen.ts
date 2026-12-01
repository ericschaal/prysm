import type { Status } from './status';

/** Which panels the main screen shows around the status card. */
export interface ScreenLayout {
  /** The portal's QR code takes the place of the lights card: set up lights first. */
  setupFirst: boolean;
  /** The portal address panel beside the settings. */
  portalPanel: boolean;
}

/**
 * `portalAddress`: where the lights are set up, once known. `answered`: the
 * service has given a state. A slim TV without an address has no portal to
 * show yet.
 */
export function screenLayout(
  status: Status,
  {
    slim,
    answered,
    portalAddress,
  }: { slim: boolean; answered: boolean; portalAddress: string | null },
): ScreenLayout {
  const setupFirst = status.kind === 'set_up_lights' && !!portalAddress;
  return {
    setupFirst,
    portalPanel: !setupFirst && (!!portalAddress || !answered || !slim),
  };
}
