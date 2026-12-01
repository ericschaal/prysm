/** What the TV service asks of the person (its `problem`), in both packages. */
import type { Asked, Fix } from '@prysm/webos-platform';
import type { Headline, PrimaryAction, Status } from './status';

/**
 * What the button can do about what the service asks: try again (full: the
 * target again; slim: capture stopped and started), set up the service, or
 * nothing that could help.
 */
export type Remedy = Extract<PrimaryAction, 'retry' | 'setup' | 'none'>;

/** Keyed by every fix, so the compiler keeps them in step. */
const fixRemedies: Record<Fix, Remedy> = {
  try_again: 'retry',
  change_settings: 'none',
  set_up: 'setup',
  unsupported: 'none',
  restart_tv: 'none',
};

/** What the button can do about `asked`: lights that stopped answering are tried again. */
export const remedyOf = (asked: Asked): Remedy =>
  asked.step === 'unanswered' ? 'retry' : fixRemedies[asked.fix];

/**
 * `asked` as the card says it, headed by `what` stopped. `enabled`: its
 * button can be pressed now.
 */
export function askedStatus(
  asked: Asked,
  what: Headline,
  enabled: boolean,
): Status {
  if (asked.step === 'unanswered')
    return { kind: 'lights_gave_up', canRetry: enabled };
  switch (asked.fix) {
    case 'try_again':
      return { kind: 'stopped', what, remedy: enabled ? 'retry' : 'none' };
    case 'change_settings':
      return { kind: 'stopped', what, remedy: 'settings' };
    case 'set_up':
      return { kind: 'service_missing', canSetUp: enabled };
    case 'unsupported':
      return { kind: 'capture_unsupported' };
    case 'restart_tv':
      return { kind: 'restart_tv' };
  }
}
