/**
 * What the status card says: one situation at a time, as a closed union.
 * The rules ([full](./full.ts), [slim](./slim.ts)) choose it from the
 * [facts](./facts.ts); the [words](./copy.ts) and the view only read it.
 */
import type {
  LightingFailure,
  LightingTarget,
  OutputIssue,
} from '@prysm/application-client';
import type { WaitingFor } from '@prysm/contracts/application-reading';

/**
 * A failure's headline: what stopped, or what the lights do while the
 * service asks for something.
 */
export type Headline =
  | 'screen_sync_stopped'
  | 'screen_sync_not_started'
  | 'screen_sync_on'
  | 'effects_stopped'
  | 'effects_on'
  | 'lights_off'
  | 'capture_stopped'
  | 'prysm_stopped';

export type Status =
  // The TV service.
  | { kind: 'connecting' }
  | { kind: 'service_missing'; canSetUp: boolean }
  /** The app and its service are different packages. */
  | { kind: 'reinstall'; serviceMissing: boolean }
  | { kind: 'restarting' }
  /** A worker phase newer than this app. */
  | { kind: 'updating' }
  // Setup that comes first.
  | { kind: 'set_up_lights' }
  /** Slim: no Prysm address yet. */
  | { kind: 'set_up_address'; canAdd: boolean }
  | { kind: 'settings_unreadable' }
  // What stopped. `remedy`: Try again, a hint at the settings, or neither.
  | { kind: 'stopped'; what: Headline; remedy: 'retry' | 'settings' | 'none' }
  /** The lights stopped answering and Prysm stopped trying. */
  | { kind: 'lights_gave_up'; canRetry: boolean }
  | { kind: 'capture_unsupported' }
  | { kind: 'restart_tv' }
  /** The session stopped responding. */
  | { kind: 'not_responding' }
  // The lights.
  | { kind: 'on' }
  | { kind: 'off' }
  | { kind: 'lights_off'; failure: LightingFailure }
  | { kind: 'lights_unreachable'; target: LightingTarget }
  | { kind: 'not_showing_sync'; issue: Exclude<OutputIssue, 'unreachable'> }
  /** A requested mode waits for its video or its lights; Power cancels. */
  | { kind: 'waiting'; for: WaitingFor }
  /** Another sender drives the lights. */
  | { kind: 'live_stream' }
  /** A target or session state newer than this app. */
  | { kind: 'newer_prysm' }
  /** Slim: the lights' state is not known here. */
  | { kind: 'lights_unknown' }
  // The TV and its picture.
  | { kind: 'asleep' }
  | { kind: 'screen_saver' }
  /** The TV shows no video, and no picture arrives either. */
  | { kind: 'no_video' }
  /** Full: screen sync runs and no picture has arrived yet. */
  | { kind: 'no_picture' }
  | { kind: 'video_refused' }
  /** Full: screen sync is chosen and nothing more is known. */
  | { kind: 'screen_sync' }
  // Slim: the stream to Prysm.
  | { kind: 'sending' }
  | { kind: 'capture_off' }
  | { kind: 'stopping_capture' }
  | { kind: 'paused' }
  | { kind: 'waiting_for_prysm' }
  | { kind: 'capture_waiting' }
  | { kind: 'encoder_failed' }
  | { kind: 'version_differs' }
  | { kind: 'receiver_failed' };

/**
 * The primary button is about the service on this TV only; what the lights
 * do is chosen with the lighting modes. Slim can also ask for the Prysm
 * address.
 */
export type PrimaryAction = 'none' | 'setup' | 'retry' | 'address';

/** What the card's button does for `status`. */
export function actionOf(status: Status): PrimaryAction {
  switch (status.kind) {
    case 'service_missing':
      return status.canSetUp ? 'setup' : 'none';
    case 'stopped':
      return status.remedy === 'retry' ? 'retry' : 'none';
    case 'lights_gave_up':
      return status.canRetry ? 'retry' : 'none';
    case 'set_up_address':
      return status.canAdd ? 'address' : 'none';
    default:
      return 'none';
  }
}

/** The service must be set up before the lights can be used from here. */
export function needsServiceSetup(status: Status): boolean {
  return (
    status.kind === 'service_missing' ||
    (status.kind === 'reinstall' && status.serviceMissing)
  );
}
