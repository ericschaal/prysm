/** The status card: one title, one line under it, and the service's button. */
import type { ReactNode } from 'react';
import { actionLabels, type PrimaryAction } from './status';

export function StatusCard({
  title,
  description,
  attention,
  power,
  children,
}: {
  title: string;
  description: string;
  attention: boolean;
  /** The title is the lights' power (On, Off), which is set larger. */
  power: boolean;
  children?: ReactNode;
}) {
  return (
    <section
      className={`card overview${attention ? ' attention' : ''}`}
      aria-labelledby="status-title"
    >
      <div className="status-head" role="status" aria-live="polite">
        <h1 id="status-title" className={power ? 'power-title' : undefined}>
          {title}
        </h1>
      </div>
      <p id="status-description" className="description">
        {description}
      </p>
      {children}
    </section>
  );
}

/** The one button about the service on this TV. `busy`: a command is on its way. */
export function PrimaryButton({
  action,
  busy,
  onPress,
}: {
  action: Exclude<PrimaryAction, 'none'>;
  busy: boolean;
  onPress: () => void;
}) {
  return (
    <button
      id="primary"
      type="button"
      className="card-action"
      disabled={busy}
      aria-busy={busy || undefined}
      onClick={onPress}
    >
      {actionLabels[action]}
    </button>
  );
}
