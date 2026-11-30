/**
 * The status card's words that both packages use, and the primary
 * button's labels.
 */
import { outputIssueHeadline } from '@prysm/application-client';
import { type Asked, type Flavor, type State } from '@prysm/webos-platform';
import type { PrimaryAction } from './situation';

/** The status card's words, without its button. */
export interface Copy {
  title: string;
  description: string;
  attention: boolean;
  button?: PrimaryAction;
  setup?: 'service' | 'lights';
}

/** Before a state: waiting for the service's first reply, or no service. */
export const linkCopy: Record<'connecting' | 'missing', Copy> = {
  connecting: {
    title: 'Connecting…',
    description: 'Checking Prysm on this TV.',
    attention: false,
  },
  missing: {
    title: 'Prysm needs setting up',
    description: 'Set up its service on this TV to start.',
    button: 'setup',
    setup: 'service',
    attention: true,
  },
};

export function note(title: string, description: string): Copy {
  return { title, description, attention: false };
}
export function warning(title: string, description: string): Copy {
  return { title, description, attention: true };
}

export function problemCopy(asked: Asked, title: string, flavor: Flavor): Copy {
  if (asked.step === 'unanswered')
    return warning(
      outputIssueHeadline('unreachable'),
      flavor === 'full'
        ? 'Prysm stopped trying. Check them, then try again.'
        : 'Prysm stopped trying. Check Prysm, then try again.',
    );
  switch (asked.fix) {
    case 'try_again':
      return warning(title, '');
    case 'change_settings':
      return warning(
        title,
        flavor === 'full'
          ? 'Change the settings in the web portal.'
          : 'Change the settings in Prysm’s web portal.',
      );
    case 'set_up':
      return linkCopy.missing;
    case 'unsupported':
      return warning(
        'Capture not supported',
        'This TV doesn’t let Prysm capture its picture.',
      );
    case 'restart_tv':
      return warning(
        'Restart the TV',
        'Prysm can’t capture again until the TV restarts.',
      );
  }
}

export const actionLabels: Record<PrimaryAction, string> = {
  none: '',
  setup: 'Set up service',
  retry: 'Try again',
  address: 'Add Prysm address',
};

const captureName: Record<Flavor, string> = {
  full: 'Screen sync',
  slim: 'Capture',
};

export function refusedVideo(flavor: Flavor): Copy {
  return note(
    'Video can’t be captured',
    `${captureName[flavor]} continues when the video changes.`,
  );
}

export const setupLights: Copy = {
  ...warning(
    'Set up your lights',
    'You add them from your phone, in the web portal.',
  ),
  setup: 'lights',
};
export const updating = note('Updating…', 'Update this app if this stays.');

/**
 * What the TV keeps Prysm from showing, or `null`: unreadable settings;
 * and while the lights use its picture, a TV that is not active, or no
 * video while no picture arrives either. `arriving`: frames arrive; without
 * video they are the TV's menus, and the lights follow them.
 */
export function tvCopy(
  state: State,
  usesPicture: boolean,
  arriving: boolean,
): Copy | null {
  if (state.unreadable !== undefined)
    return warning(
      'Couldn’t read settings',
      'Change a setting below to save new ones.',
    );
  if (!usesPicture) return null;
  if (state.power !== 'active')
    return note(
      state.power === 'screen_saver' ? 'Screen saver is on' : 'TV is asleep',
      `${captureName[state.flavor]} continues when the TV wakes up.`,
    );
  if (state.video === 'unavailable' && !arriving)
    return note(
      'Waiting for video',
      'Choose an input or play something on the TV.',
    );
  return null;
}
