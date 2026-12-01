/** The slim package's status: this TV sends its picture to Prysm on a computer. */
import { askedStatus, remedyOf } from './asked';
import type { Lights, SlimFacts } from './facts';
import type { Status } from './status';
import { tvStatus } from './tv';

/**
 * What the lights do while they don't use this TV's picture (off, their own
 * effects, or not answering either), else `null`: this TV's capture then
 * has nothing to add.
 */
function idleStatus(lights: Lights | null): Status | null {
  switch (lights?.kind) {
    case 'off':
      return lights.failure
        ? { kind: 'lights_off', failure: lights.failure }
        : { kind: 'off' };
    case 'effects':
      return { kind: 'on' };
    case 'unanswered':
      return { kind: 'lights_unreachable', target: lights.target };
    case 'starting':
      return lights.target === 'effects' ? { kind: 'on' } : null;
    case 'failed':
      return lights.target === 'effects'
        ? { kind: 'stopped', what: 'effects_stopped', remedy: 'none' }
        : null;
    default:
      return null;
  }
}

/** The first rule that applies decides. */
export function slimStatus(facts: SlimFacts): Status {
  const { asked, lights, link, phase } = facts;
  const idle = idleStatus(lights);
  // Idle lights have no use for a capture that stopped; a missing service
  // is said either way.
  if (asked && (!idle || remedyOf(asked) === 'setup'))
    return askedStatus(asked, 'capture_stopped', phase !== 'stopping');
  if (!facts.lightsSetUp && facts.address) return { kind: 'set_up_lights' };
  if (phase === 'unknown') return { kind: 'updating' };
  if (facts.unreadable) return { kind: 'settings_unreadable' };
  const tv = facts.enabled && !idle ? tvStatus(facts, facts.capturing) : null;
  if (tv) return tv;
  if (!facts.address)
    return {
      kind: 'set_up_address',
      canAdd: phase !== 'stopping' && !facts.enabled && !facts.drafted,
    };
  if (idle) return idle;
  // The running worker's own failures, as its link says them.
  if (link === 'encoder_failed') return { kind: 'encoder_failed' };
  if (link === 'version_differs') return { kind: 'version_differs' };
  if (link === 'receiver_failed') return { kind: 'receiver_failed' };
  if (phase === 'stopping') return { kind: 'stopping_capture' };
  const syncing = lights?.kind === 'sync' || lights?.kind === 'starting';
  if (!facts.enabled && !syncing) return { kind: 'capture_off' };
  if (link === 'paused') return { kind: 'paused' };
  if (link === 'waiting') return { kind: 'waiting_for_prysm' };
  if (link === 'capture_waiting') return { kind: 'capture_waiting' };
  if (link === 'refused') return { kind: 'video_refused' };
  if (syncing) return { kind: 'on' };
  if (facts.capturing) return { kind: 'sending' };
  return { kind: 'lights_unknown' };
}
