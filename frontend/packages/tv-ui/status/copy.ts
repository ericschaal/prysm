/** The status card's words: every status has its own, written once. */
import {
  outputIssueHeadline,
  plainFailure,
  unreachable,
  whenLightsAnswer,
} from '@prysm/application-client';
import type { Flavor } from '@prysm/webos-platform';
import type { Headline, PrimaryAction, Status } from './status';

export interface Words {
  title: string;
  description: string;
  /** Something needs the person. */
  attention: boolean;
}

const note = (title: string, description = ''): Words => ({
  title,
  description,
  attention: false,
});
const warning = (title: string, description = ''): Words => ({
  title,
  description,
  attention: true,
});

export const actionLabels: Record<PrimaryAction, string> = {
  none: '',
  setup: 'Set up service',
  retry: 'Try again',
  address: 'Add Prysm address',
};

const headlines: Record<Headline, string> = {
  screen_sync_stopped: 'Screen sync stopped',
  screen_sync_not_started: 'Screen sync didn’t start',
  screen_sync_on: 'Screen sync on',
  effects_stopped: 'WLED effects stopped',
  effects_on: 'WLED effects on',
  lights_off: 'Lights off',
  capture_stopped: 'Capture stopped',
  prysm_stopped: 'Prysm stopped',
};

/** What uses this TV's picture, as each package calls it. */
const captureName: Record<Flavor, string> = {
  full: 'Screen sync',
  slim: 'Capture',
};

/**
 * `status` in words, as the package `flavor` says them: full says more
 * about the lights it drives; slim names Prysm's web portal on the computer.
 */
export function wordsOf(status: Status, flavor: Flavor): Words {
  const full = flavor === 'full';
  switch (status.kind) {
    case 'connecting':
      return note('Connecting…', 'Checking Prysm on this TV.');
    case 'service_missing':
      return warning(
        'Prysm needs setting up',
        'Set up its service on this TV to start.',
      );
    case 'reinstall':
      return warning(
        'Reinstall Prysm',
        'The app and its TV service don’t match.',
      );
    case 'restarting':
      return note('Restarting Prysm…');
    case 'updating':
      return note('Updating…', 'Update this app if this stays.');
    case 'set_up_lights':
      return warning(
        'Set up your lights',
        'You add them from your phone, in the web portal.',
      );
    case 'set_up_address':
      return note('Set up this TV', 'Enter the address of Prysm’s web portal.');
    case 'settings_unreadable':
      return warning(
        'Couldn’t read settings',
        'Change a setting below to save new ones.',
      );
    case 'stopped': {
      let hint = '';
      if (status.remedy === 'settings')
        hint = full
          ? 'Change the settings in the web portal.'
          : 'Change the settings in Prysm’s web portal.';
      return warning(headlines[status.what], hint);
    }
    case 'lights_gave_up':
      return warning(
        outputIssueHeadline('unreachable'),
        full
          ? 'Prysm stopped trying. Check them, then try again.'
          : 'Prysm stopped trying. Check Prysm, then try again.',
      );
    case 'capture_unsupported':
      return warning(
        'Capture not supported',
        'This TV doesn’t let Prysm capture its picture.',
      );
    case 'restart_tv':
      return warning(
        'Restart the TV',
        'Prysm can’t capture again until the TV restarts.',
      );
    case 'not_responding':
      return warning('Prysm stopped responding', 'This takes a moment.');
    case 'on':
      return note('On');
    case 'off':
      return note('Off');
    case 'lights_off':
      return warning(
        'Lights off',
        full ? plainFailure(status.failure, 'off', 'WLED effects') : '',
      );
    case 'lights_unreachable':
      return warning(
        outputIssueHeadline('unreachable'),
        full ? whenLightsAnswer(status.target, 'WLED effects') : '',
      );
    case 'not_showing_sync':
      return warning(outputIssueHeadline(status.issue));
    case 'waiting':
      return note(
        status.for === 'capture'
          ? 'Waiting for video'
          : 'Waiting for the lights',
        'Press Power to cancel.',
      );
    case 'live_stream':
      return note(
        'Live stream detected',
        'Choose a mode to control the lights.',
      );
    case 'newer_prysm':
      return note(
        'Prysm is newer than this app',
        'Update the app to see what the lights do.',
      );
    case 'lights_unknown':
      return note('Power unknown');
    case 'asleep':
    case 'screen_saver':
      return note(
        status.kind === 'asleep' ? 'TV is asleep' : 'Screen saver is on',
        `${captureName[flavor]} continues when the TV wakes up.`,
      );
    case 'no_video':
      return note(
        'Waiting for video',
        'Choose an input or play something on the TV.',
      );
    case 'no_picture':
      return note(
        'Waiting for video',
        'Screen sync starts when a picture arrives.',
      );
    case 'video_refused':
      return note(
        'Video can’t be captured',
        `${captureName[flavor]} continues when the video changes.`,
      );
    case 'screen_sync':
      return note('Screen sync');
    case 'sending':
      return note('Sending the picture');
    case 'capture_off':
      return note(
        'Capture off',
        'Choose Screen sync to use this TV’s picture.',
      );
    case 'stopping_capture':
      return note('Stopping capture…');
    case 'paused':
      return note(
        'Paused by Prysm',
        'Capture resumes when Prysm requests the picture.',
      );
    case 'waiting_for_prysm':
      return note(
        'Waiting for Prysm',
        'Check the Prysm address and that Prysm is running.',
      );
    case 'capture_waiting':
      return note(
        'Waiting for video',
        'Capture resumes when the video signal changes.',
      );
    case 'encoder_failed':
      return warning(
        'Encoding not supported',
        'Choose another encoding in Prysm’s web portal.',
      );
    case 'version_differs':
      return warning(
        'Update Prysm or TV app',
        'Update the older of Prysm and this app.',
      );
    case 'receiver_failed':
      return warning(
        'Prysm stopped receiving',
        'Open Prysm’s web portal for details.',
      );
    default:
      return unreachable(status);
  }
}
