/**
 * The facts the status card is decided from. This is the one place its three
 * sources meet: the supervisor's state, the worker's status inside it, and
 * the portal that drives the lights. The rules read facts only.
 */
import {
  lightingSituation,
  pictureOf,
  type LightingSituation,
  type OutputIssue,
  type Picture,
} from '@prysm/application-client';
import type {
  LightingControl,
  WaitingFor,
} from '@prysm/contracts/application-reading';
import {
  isCapturing,
  problemOf,
  slimLink,
  type Asked,
  type SlimLink,
  type State,
} from '@prysm/webos-platform';
import type { PortalSnapshot } from '../portal-connection';
import type { SavedPreferences } from '../preferences';
import type { Headline } from './status';

type FullState = Extract<State, { flavor: 'full' }>;
type SlimState = Extract<State, { flavor: 'slim' }>;

/** What the status card reads from the portal that drives the lights. */
export interface PortalReading {
  /** Its settings have an output. */
  lights: boolean;
  /** What the lights do, by its own state. */
  lighting: LightingSituation;
  /** `null` from a Prysm that does not say it. */
  control: LightingControl | null;
  /** Why the lights don't show screen sync while it runs. */
  issue: OutputIssue | null;
}

export function portalReading(snapshot: PortalSnapshot): PortalReading {
  return {
    lights: !!snapshot.settings.output,
    lighting: lightingSituation(snapshot),
    control: snapshot.control ?? null,
    issue: snapshot.device.issue ?? null,
  };
}

/**
 * Whether frames arrive while screen sync runs. `unmeasured`: the portal
 * has not measured yet and the worker reports no frames.
 */
export type SyncPicture = Picture | 'unmeasured';

/**
 * What the lights do: the portal's situation, with screen sync's picture
 * and its lights' issue settled between the portal and the worker.
 */
export type Lights =
  | Exclude<LightingSituation, { kind: 'sync' }>
  | { kind: 'sync'; picture: SyncPicture; issue: OutputIssue | null };

/** What both packages know. */
interface TvFacts {
  /** What the service asks of the person; `null` while it asks nothing. */
  asked: Asked | null;
  /** The saved settings could not be read. */
  unreadable: boolean;
  power: State['power'];
  /** The TV says it shows no video. */
  noVideo: boolean;
  /** Frames flow, as the worker says. */
  capturing: boolean;
  /** The portal has lights; also assumed while no portal answers. */
  lightsSetUp: boolean;
}

export interface FullFacts extends TvFacts {
  flavor: 'full';
  phase: FullState['worker']['phase'];
  /** Try again has a target to ask for. */
  targetKnown: boolean;
  /** The running worker gave its portal's address. */
  portal: boolean;
  /** By the portal once it answers; as the worker last said before. */
  lights: Lights;
  /** What a failure is headed with, by the same rule. */
  headline: Headline;
  /** A requested mode waits for this to recover. */
  waiting: WaitingFor | null;
  /** Another sender drives the lights. */
  external: boolean;
}

export interface SlimFacts extends TvFacts {
  flavor: 'slim';
  phase: SlimState['worker']['phase'];
  /** Capture is switched on. */
  enabled: boolean;
  /** A Prysm address is saved. */
  address: boolean;
  /** A Prysm address is in the draft being edited. */
  drafted: boolean;
  /** The running worker's stream to Prysm; `null` without one. */
  link: SlimLink['state'] | null;
  /** By the computer's portal; `null` until it answers. */
  lights: Lights | null;
}

export type Facts = FullFacts | SlimFacts;

function lightsOf(portal: PortalReading, capturing: boolean): Lights {
  const { lighting } = portal;
  if (lighting.kind !== 'sync') return lighting;
  let picture: SyncPicture = capturing ? 'arriving' : 'unmeasured';
  if (lighting.input) picture = pictureOf(lighting.input);
  return { kind: 'sync', picture, issue: portal.issue };
}

/** Full, before its portal answers: the target and issue the worker last reported. */
function lastReported(state: FullState): Lights {
  const { target, worker } = state;
  const issue = worker.phase === 'running' ? (worker.lights ?? null) : null;
  switch (target) {
    case 'unknown':
      return { kind: 'unknown', failure: null, message: null };
    case 'screen_sync':
      return {
        kind: 'sync',
        picture: isCapturing(state) ? 'arriving' : 'quiet',
        issue,
      };
    case 'off':
    case 'effects':
      if (issue === 'unreachable')
        return { kind: 'unanswered', target, failure: null };
      return { kind: target, failure: null };
  }
}

/**
 * Full: what the lights do or what stopped, a failure's headline: the
 * portal's word while it answers, else the target's (with no worker, Prysm
 * itself stopped).
 */
function headlineOf(
  state: FullState,
  lighting: LightingSituation | undefined,
): Headline {
  switch (lighting?.kind) {
    case 'failed':
      if (lighting.target === 'effects') return 'effects_stopped';
      return lighting.fromEffects
        ? 'screen_sync_not_started'
        : 'screen_sync_stopped';
    case 'off':
      return 'lights_off';
    case 'effects':
      return 'effects_on';
    case 'sync':
      return 'screen_sync_on';
  }
  switch (state.target) {
    case 'screen_sync':
      return 'screen_sync_stopped';
    case 'effects':
      return 'effects_stopped';
    case 'off':
      return state.worker.phase === 'asking' ? 'prysm_stopped' : 'lights_off';
    case 'unknown':
      return 'prysm_stopped';
  }
}

export function factsOf(
  state: State,
  draft: SavedPreferences,
  portal: PortalReading | null,
): Facts {
  const capturing = isCapturing(state);
  const tv: TvFacts = {
    asked: problemOf(state)?.asked ?? null,
    unreadable: state.unreadable !== undefined,
    power: state.power,
    noVideo: state.video === 'unavailable',
    capturing,
    lightsSetUp: portal?.lights ?? true,
  };
  if (state.flavor === 'full')
    return {
      ...tv,
      flavor: 'full',
      phase: state.worker.phase,
      targetKnown: state.target !== 'unknown',
      portal: state.worker.phase === 'running' && !!state.worker.portal,
      lights: portal ? lightsOf(portal, capturing) : lastReported(state),
      headline: headlineOf(state, portal?.lighting),
      waiting: portal?.control?.waiting ?? null,
      external: portal?.control?.external ?? false,
    };
  return {
    ...tv,
    flavor: 'slim',
    phase: state.worker.phase,
    enabled: state.enabled,
    address: !!state.preferences.prysm_address,
    drafted: !!draft.prysm_address,
    link: slimLink(state)?.state ?? null,
    lights: portal ? lightsOf(portal, capturing) : null,
  };
}
