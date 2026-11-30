import type { State } from '@prysm/webos-platform';
import type { Status } from './status';

/**
 * What the TV itself keeps its picture from, in both packages: a TV that is
 * not active (a power this app does not know reads as asleep), or no video
 * while no picture arrives either. `arriving`: frames arrive; without video
 * they are the TV's menus, and the lights follow them.
 */
export function tvStatus(
  tv: { power: State['power']; noVideo: boolean },
  arriving: boolean,
): Status | null {
  if (tv.power === 'screen_saver') return { kind: 'screen_saver' };
  if (tv.power !== 'active') return { kind: 'asleep' };
  if (tv.noVideo && !arriving) return { kind: 'no_video' };
  return null;
}
