import {
  outputIssueHeadline,
  pictureOf,
  plainFailure,
  unreachable,
  whenLightsAnswer,
  type LightingSituation,
} from '@prysm/application-client';
import {
  fullPortal,
  isCapturing,
  problemOf,
  type LightingTarget,
} from '@prysm/webos-platform';
import {
  noLights,
  remedyOf,
  type FullState,
  type PortalFacts,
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

/**
 * Full: why the lights don't show screen sync, or that they don't answer
 * whatever was chosen, as the lights card says it: by the portal's state
 * once it is known (while screen sync runs), as the worker last said
 * before.
 */
function lightsIssue(
  state: FullState,
  portal: PortalFacts | null,
): string | null {
  if (portal?.lighting)
    return portal.lighting.kind === 'sync' ? (portal.issue ?? null) : null;
  return state.worker.phase === 'running'
    ? (state.worker.lights ?? null)
    : null;
}

/**
 * Full: what the lights do or what stopped, the headline of a failure: the
 * portal's word while it answers, else the target's (with no worker,
 * Prysm itself stopped).
 */
function headlineOf(
  state: FullState,
  lighting: LightingSituation | undefined,
): string {
  switch (lighting?.kind) {
    case 'failed':
      if (lighting.target === 'effects') return 'WLED effects stopped';
      return lighting.fromEffects
        ? 'Screen sync didn’t start'
        : 'Screen sync stopped';
    case 'off':
      return 'Lights off';
    case 'effects':
      return 'WLED effects on';
    case 'sync':
      return 'Screen sync on';
  }
  switch (state.target) {
    case 'screen_sync':
      return 'Screen sync stopped';
    case 'effects':
      return 'WLED effects stopped';
    case 'off':
      return state.worker.phase === 'asking' ? 'Prysm stopped' : 'Lights off';
    case 'unknown':
      return 'Prysm stopped';
    default:
      return unreachable(state.target);
  }
}

function issueCopy(issue: string, target: LightingTarget): Copy {
  return warning(
    outputIssueHeadline(issue),
    issue === 'unreachable' ? whenLightsAnswer(target, 'WLED effects') : '',
  );
}

export function usesTvPicture(
  state: FullState,
  lighting?: LightingSituation,
): boolean {
  if (!lighting) return state.target === 'screen_sync';
  return (
    lighting.kind === 'sync' ||
    (lighting.kind === 'starting' && lighting.target === 'screen_sync')
  );
}

export function fullStatus(state: FullState, portal: PortalFacts | null): Copy {
  const phase = state.worker.phase;
  const lighting = portal?.lighting;
  const problem = problemOf(state);
  if (phase === 'stopping' && !problem) return note('Restarting Prysm…', '');
  if (noLights(portal) && (!problem || remedyOf(problem.asked) !== 'setup'))
    return setupLights;
  if (phase === 'unknown') return updating;
  if (problem) {
    const remedy = remedyOf(problem.asked);
    const disabled =
      phase === 'stopping' ||
      (remedy === 'retry' && state.target === 'unknown');
    return {
      ...problemCopy(problem.asked, headlineOf(state, lighting), 'full'),
      button: disabled ? 'none' : remedy,
    };
  }
  if (lighting?.kind === 'faulted')
    return warning('Prysm stopped responding', 'This takes a moment.');
  const waiting = portal?.control?.waiting;
  if (waiting)
    return note(
      waiting === 'capture' ? 'Waiting for video' : 'Waiting for the lights',
      'Press Power to cancel.',
    );
  if (portal?.control?.external)
    return note('Live stream detected', 'Choose a mode to control the lights.');
  if (lighting?.kind === 'failed')
    return warning(headlineOf(state, lighting), '');
  // By the portal's state once it says; as the worker last said before.
  const input = lighting?.kind === 'sync' ? lighting.input : undefined;
  const picture = input ? pictureOf(input) : undefined;
  const flowing = picture ? picture === 'arriving' : isCapturing(state);
  const tv = tvCopy(state, usesTvPicture(state, lighting), flowing);
  if (tv) return tv;
  if (lighting?.kind === 'unknown' || (!lighting && state.target === 'unknown'))
    return note(
      'Prysm is newer than this app',
      'Update the app to see what the lights do.',
    );
  if (lighting?.kind === 'starting') return note('On', '');
  if (lighting?.kind === 'unanswered')
    return issueCopy('unreachable', lighting.target);
  // Until the first portal state, use the service's last reported target and issue.
  const target = lighting ? null : state.target;
  const issue = lightsIssue(state, portal);
  if (issue === 'unreachable' && (target === 'off' || target === 'effects'))
    return issueCopy(issue, target);
  if (lighting?.kind === 'off' && lighting.failure)
    return warning(
      'Lights off',
      plainFailure(lighting.failure, 'off', 'WLED effects'),
    );
  if (lighting?.kind === 'off' || target === 'off') return note('Off', '');
  if (lighting?.kind === 'effects' || target === 'effects')
    return note('On', '');
  if (issue) return issueCopy(issue, 'screen_sync');
  if (flowing || (lighting?.kind === 'sync' && !picture)) return note('On', '');
  if (picture === 'refused') return refusedVideo('full');
  if (fullPortal(state) && phase === 'running')
    return note(
      'Waiting for video',
      'Screen sync starts when a picture arrives.',
    );
  return note('Screen sync', '');
}
