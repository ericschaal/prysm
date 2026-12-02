import type { Failure } from '@prysm/contracts/application';

/**
 * The failure that stopped observation, or null while the stream can
 * reconnect: `unavailable` (the portal is unreachable) and `busy` (every
 * stream slot is taken, one frees up) reconnect; every other kind is final.
 */
export function terminalStreamFailure(error: Failure | null | undefined) {
  return error && error.kind !== 'unavailable' && error.kind !== 'busy'
    ? error
    : null;
}

/** Retry delay in milliseconds, starting at attempt zero after the last event. */
export const reconnectDelayMs = (attempt: number) =>
  Math.min(5000, 250 * 2 ** attempt);

/** How long after a lost connection the stream reconnected `tries` times. */
function reconnectedBy(tries: number) {
  let total = 0;
  for (let attempt = 0; attempt < tries; attempt++)
    total += reconnectDelayMs(attempt);
  return total;
}

/** Keep the last state through four retries and one initial response interval. */
export const STALE_MS = reconnectedBy(4) + reconnectDelayMs(0);
