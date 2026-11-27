import {
  isCapturing,
  isPaused,
  isRefused,
  problemOf,
  slimLink,
} from '@prysm/webos-platform';
import type { SavedPreferences } from '../preferences';
import {
  noLights,
  remedyOf,
  type PortalFacts,
  type SlimState,
} from './situation';
import {
  note,
  warning,
  refusedVideo,
  problemCopy,
  setupLights,
  tvCopy,
  updating,
  type Copy,
} from './copy';

function idleStatus(lighting: PortalFacts['lighting']): Copy | null {
  if (lighting?.kind === 'off')
    return lighting.failure ? warning('Lights off', '') : note('Off', '');
  if (lighting?.kind === 'effects') return note('On', '');
  if (lighting?.kind === 'unanswered')
    return warning('Can’t reach the lights', '');
  if (!lighting || !('target' in lighting) || lighting.target !== 'effects')
    return null;
  switch (lighting.kind) {
    case 'starting':
      return note('On', '');
    case 'failed':
      return warning('WLED effects stopped', '');
  }
}

export function slimStatus(
  state: SlimState,
  draft: SavedPreferences,
  portal: PortalFacts | null,
): Copy {
  const phase = state.worker.phase;
  const problem = problemOf(state);
  const lighting = portal?.lighting;
  const idle = idleStatus(lighting);
  if (problem) {
    const remedy = remedyOf(problem.asked);
    if (remedy === 'setup' || !idle)
      return {
        ...problemCopy(problem.asked, 'Capture stopped', 'slim'),
        button: phase === 'stopping' ? 'none' : remedy,
      };
  }
  if (noLights(portal) && state.preferences.prysm_address) return setupLights;
  if (phase === 'unknown') return updating;
  const tv = tvCopy(state, state.enabled && !idle);
  if (tv) return tv;
  if (!state.preferences.prysm_address)
    return {
      ...note('Set up this TV', 'Enter the address of Prysm’s web portal.'),
      button:
        phase !== 'stopping' && !state.enabled && !draft.prysm_address
          ? 'address'
          : 'none',
    };
  if (idle) return idle;
  // The running worker's own failures, as its link says them.
  const link = slimLink(state)?.state;
  if (link === 'encoder_failed')
    return warning(
      'Encoding not supported',
      'Choose another encoding in Prysm’s web portal.',
    );
  if (link === 'version_differs')
    return warning(
      'Update Prysm or TV app',
      'Update the older of Prysm and this app.',
    );
  if (link === 'receiver_failed')
    return warning(
      'Prysm stopped receiving',
      'Open Prysm’s web portal for details.',
    );
  if (phase === 'stopping') return note('Stopping capture…', '');
  const modeActive = lighting?.kind === 'sync' || lighting?.kind === 'starting';
  if (!state.enabled && !modeActive)
    return note('Capture off', 'Choose Screen sync to use this TV’s picture.');
  if (isPaused(state))
    return note(
      'Paused by Prysm',
      'Capture resumes when Prysm requests the picture.',
    );
  if (link === 'waiting')
    return note(
      'Waiting for Prysm',
      'Check the Prysm address and that Prysm is running.',
    );
  if (link === 'capture_waiting')
    return note(
      'Waiting for video',
      'Capture resumes when the video signal changes.',
    );
  if (isRefused(state)) return refusedVideo('slim');
  if (modeActive) return note('On', '');
  if (isCapturing(state)) return note('Sending the picture', '');
  return note('Power unknown', '');
}
