import type { Flavor } from '@prysm/webos-platform';
import type { SavedPreferences } from './preferences';
import { lastState, type Link } from './service';
import { cardCopy } from './status';
import { actionLabels } from './status/copy';
import { type PortalFacts, type PrimaryAction } from './status/situation';

export interface TvScreen {
  action: PrimaryAction;
  title: string;
  description: string;
  attention: boolean;
  label: string;
  changing: boolean;
  /** The app and its TV service are different packages: nothing to press. */
  mismatch: boolean;
  /** The portal's QR code takes the place of the lights card: set up lights first. */
  setupFirst: boolean;
  needsServiceSetup: boolean;
  /** The portal address panel beside the settings. */
  portalPanel: boolean;
}

/**
 * The main screen: the status card's words and its
 * button, and which panels show. `changing` is a command on its way.
 */
export function tvScreen({
  flavor,
  link,
  draft,
  portal,
  changing,
  portalAddress,
}: {
  flavor: Flavor;
  link: Link;
  draft: SavedPreferences;
  portal: PortalFacts | null;
  changing: boolean;
  portalAddress: string | null;
}): TvScreen {
  const copy = cardCopy(link, draft, portal);
  // Missing service keeps its last state for package checks and capture details.
  const state = lastState(link);
  const slim = flavor === 'slim';
  const mismatch = !!state && state.flavor !== flavor;
  const action = mismatch ? 'none' : (copy.button ?? 'none');
  const setupFirst = copy.setup === 'lights' && !mismatch && !!portalAddress;
  return {
    action,
    title: mismatch ? 'Reinstall Prysm' : copy.title,
    description: mismatch
      ? 'The app and its TV service don’t match.'
      : copy.description,
    attention: copy.attention || mismatch,
    label: actionLabels[action],
    changing,
    mismatch,
    setupFirst,
    needsServiceSetup: copy.setup === 'service',
    portalPanel: !setupFirst && (!!portalAddress || !state || !slim),
  };
}
