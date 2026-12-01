/** The Diagnostics text: the one place for technical words. */
import { REFUSED_VIDEO } from '@prysm/application-client';
import {
  captureFps,
  fullPortal,
  isCapturing,
  isEnabled,
  problemOf,
  slimLink,
  type State,
} from '@prysm/webos-platform';
/** The short names of the slim stream encodings (chosen in Prysm's portal). */
const encodingNames = new Map<string, string>([
  ['h264_hardware', 'Hardware H.264'],
  ['h264_software', 'Software H.264'],
  ['raw', 'Uncompressed'],
]);

/**
 * The short name of an encoding, as Diagnostics shows it; one newer than
 * this app (the service passes it on) is shown as the service names it.
 */
export function encodingName(encoding: string): string {
  return encodingNames.get(encoding) ?? encoding;
}

/** The capture rate the TV reports, for Diagnostics; `null` when none. */
export function captureRate(state: State | null): string | null {
  const fps = state && captureFps(state);
  if (fps === null) return null;
  return fps > 0 ? `${fps} frames per second` : 'No frames yet';
}

const powerNames = {
  unknown: 'unknown',
  active: 'on',
  screen_saver: 'screen saver',
  asleep: 'standby',
} as const;
const phaseNames = {
  stopped: 'stopped',
  running: 'running',
  stopping: 'stopping',
  asking: 'stopped until you choose what to do',
  unknown: 'unknown (newer than this app)',
} as const;

function capturingText(state: State) {
  if (isCapturing(state)) return 'yes';
  const link = slimLink(state)?.state;
  if (link === 'paused') return 'no, paused by Prysm (lights off)';
  if (link === 'refused') return `no. ${REFUSED_VIDEO}`;
  return 'no';
}

/**
 * The Diagnostics text: the one place for technical words. `problem` is the
 * last command's error as the service gave it.
 */
export function diagnostics(state: State | null, problem = ''): string {
  if (!state)
    return problem ? `Service unavailable: ${problem}` : 'Service unavailable.';
  const lines = [
    `Package: ${state.flavor === 'full' ? 'Prysm (lights from this TV)' : 'Prysm capture (lights controlled by the receiver)'}`,
    `TV power: ${powerNames[state.power]}`,
    `Video: ${state.video}`,
    `Enabled: ${isEnabled(state) ? 'yes' : 'no'}`,
    `Background process: ${phaseNames[state.worker.phase]}`,
    `Capturing: ${capturingText(state)}`,
    `Capture rate: ${captureRate(state) ?? 'not measured'}`,
  ];
  if (state.flavor === 'slim') {
    const link = slimLink(state);
    const encoding = link?.state === 'sending' ? link.encoding : null;
    lines.push(
      `Prysm address: ${state.preferences.prysm_address ?? 'not set'}`,
      `Stream encoding: ${encoding ? `${encodingName(encoding)} in use` : 'none in use'}`,
    );
  } else lines.push(`Web portal: ${fullPortal(state) ?? 'not open'}`);
  const asking = problemOf(state);
  if (asking) {
    const { asked, message } = asking;
    const step = asked.step === 'ask' ? asked.fix : asked.step;
    lines.push('', `${message} (asked: ${step})`);
  } else lines.push('', 'No errors reported.');
  if (state.unreadable !== undefined)
    lines.push('', `Saved settings unreadable: ${state.unreadable}`);
  if (problem) lines.push('', `Last command failed: ${problem}`);
  if (state.log.length) lines.push('', 'Recent messages:', ...state.log);
  return lines.join('\n');
}
