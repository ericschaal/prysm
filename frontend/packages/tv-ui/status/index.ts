/**
 * The status card: `factsOf` gathers what is known, the package's rules
 * choose one `Status`, and `wordsOf` says it. Nothing here keeps state.
 */
import type { Flavor } from '@prysm/webos-platform';
import type { SavedPreferences } from '../preferences';
import type { Link } from '../service';
import { factsOf, type Facts, type PortalReading } from './facts';
import { fullStatus } from './full';
import { slimStatus } from './slim';
import type { Status } from './status';

export { actionLabels, wordsOf, type Words } from './copy';
export { portalReading, type PortalReading } from './facts';
export {
  actionOf,
  needsServiceSetup,
  type PrimaryAction,
  type Status,
} from './status';

export function statusOf(facts: Facts): Status {
  return facts.flavor === 'full' ? fullStatus(facts) : slimStatus(facts);
}

/**
 * The card's status for the app of package `flavor`, by its subscription to
 * the service: none yet, a missing service, or what the state it last gave
 * says. A state of the other package asks for a reinstall, whatever it says.
 */
export function cardStatus({
  flavor,
  link,
  draft,
  portal,
}: {
  flavor: Flavor;
  link: Link;
  draft: SavedPreferences;
  portal: PortalReading | null;
}): Status {
  if (link.status === 'connecting') return { kind: 'connecting' };
  const status: Status =
    link.status === 'missing'
      ? { kind: 'service_missing', canSetUp: true }
      : statusOf(factsOf(link.state, draft, portal));
  if (link.state && link.state.flavor !== flavor)
    return {
      kind: 'reinstall',
      serviceMissing: status.kind === 'service_missing',
    };
  return status;
}
