import { useState } from 'react';
import {
  failureOf,
  type Failure,
  type LightingSituation,
  type LightingTarget,
  type TargetReading,
} from '@prysm/application-client';

/** A refused command stays visible until another press or an observed lighting change. */
export function useLightingRequest<T>(
  target: TargetReading | undefined,
  kind: LightingSituation['kind'] | undefined,
  describe: (failure: Failure, asked: LightingTarget) => T,
) {
  const [pending, setPending] = useState<LightingTarget | null>(null);
  const [refusal, setRefusal] = useState<{
    target: typeof target;
    kind: typeof kind;
    detail: T;
  } | null>(null);
  if (refusal && (refusal.target !== target || refusal.kind !== kind))
    setRefusal(null);

  async function run(
    asked: LightingTarget,
    send: (target: LightingTarget) => Promise<unknown>,
  ) {
    setPending(asked);
    setRefusal(null);
    try {
      await send(asked);
    } catch (error) {
      setRefusal({ target, kind, detail: describe(failureOf(error), asked) });
    } finally {
      setPending(null);
    }
  }
  return { pending, refusal: refusal?.detail ?? null, run };
}
