/** Where the lighting modes go. */
import { remedyOf } from './status/situation';
import type { Link } from './service';

/** The command destination for the lighting controls. */
export type ModeRoute = 'portal' | 'service' | 'unavailable';

/** Where a lighting mode is sent, by the service subscription. */
export function modeRoute(link: Link): ModeRoute {
  if (link.status !== 'live' && link.status !== 'lost') return 'portal';
  const { state } = link;
  if (state.flavor !== 'full') return 'portal';
  if (state.worker.phase === 'stopping') return 'unavailable';
  if (state.worker.phase !== 'asking') return 'portal';
  return remedyOf(state.worker.problem.asked) === 'retry'
    ? 'service'
    : 'unavailable';
}
