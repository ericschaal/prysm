/** The full package's status: this TV captures and drives the lights. */
import { askedStatus, remedyOf } from './asked';
import type { FullFacts, Lights } from './facts';
import type { Status } from './status';
import { tvStatus } from './tv';

/**
 * The first rule that applies decides. What the service asks, and a faulted
 * or failed session, come before the TV's power and video: they need the
 * person, and waking the TV would not end them.
 */
export function fullStatus(facts: FullFacts): Status {
  const { asked, lights, phase } = facts;
  if (phase === 'stopping' && !asked) return { kind: 'restarting' };
  // Without lights nothing else can work, unless the service itself is missing.
  if (!facts.lightsSetUp && !(asked && remedyOf(asked) === 'setup'))
    return { kind: 'set_up_lights' };
  if (phase === 'unknown') return { kind: 'updating' };
  if (asked) {
    const retry = remedyOf(asked) === 'retry';
    const enabled = phase !== 'stopping' && (!retry || facts.targetKnown);
    return askedStatus(asked, facts.headline, enabled);
  }
  if (lights.kind === 'faulted') return { kind: 'not_responding' };
  if (facts.waiting) return { kind: 'waiting', for: facts.waiting };
  if (facts.external) return { kind: 'live_stream' };
  if (lights.kind === 'failed')
    return { kind: 'stopped', what: facts.headline, remedy: 'none' };
  if (facts.unreadable) return { kind: 'settings_unreadable' };
  switch (lights.kind) {
    case 'unknown':
      return { kind: 'newer_prysm' };
    case 'starting':
      if (lights.target === 'effects') return { kind: 'on' };
      return tvStatus(facts, facts.capturing) ?? { kind: 'on' };
    case 'unanswered':
      return { kind: 'lights_unreachable', target: lights.target };
    case 'off':
      return lights.failure
        ? { kind: 'lights_off', failure: lights.failure }
        : { kind: 'off' };
    case 'effects':
      return { kind: 'on' };
    case 'sync':
      return syncStatus(facts, lights);
  }
}

/** Screen sync runs: the TV first, then its lights, then its picture. */
function syncStatus(
  facts: FullFacts,
  { picture, issue }: Extract<Lights, { kind: 'sync' }>,
): Status {
  const tv = tvStatus(facts, picture === 'arriving');
  if (tv) return tv;
  if (issue === 'unreachable')
    return { kind: 'lights_unreachable', target: 'screen_sync' };
  if (issue) return { kind: 'not_showing_sync', issue };
  switch (picture) {
    case 'arriving':
    case 'unmeasured':
      return { kind: 'on' };
    case 'refused':
      return { kind: 'video_refused' };
    case 'quiet':
      return facts.portal ? { kind: 'no_picture' } : { kind: 'screen_sync' };
  }
}
