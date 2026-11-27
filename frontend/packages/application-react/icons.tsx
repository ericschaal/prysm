export function PrismMark() {
  return (
    <svg
      className="brand-mark"
      viewBox="0 0 32 32"
      aria-hidden="true"
      focusable="false"
    >
      <path className="brand-prism" d="M16 4 28.5 26.5h-25Z" />
      <path
        className="brand-ray"
        d="M16 4l3.6 22.5M3.5 26.5 18.2 15 28.5 26.5"
      />
    </svg>
  );
}

export function PowerIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d="M12 3.5v8M6.6 6.2a7.6 7.6 0 1 0 10.8 0" />
    </svg>
  );
}

export function SyncIcon() {
  return (
    <svg
      className="mode-icon"
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      <rect x="5.5" y="5" width="13" height="9.5" rx="1.5" />
      <path d="M9.5 19h5M12 14.5V19M2.5 7.5v5M21.5 7.5v5" />
    </svg>
  );
}

/** The lights' own effects: light moving by itself. */
export function EffectsIcon() {
  return (
    <svg
      className="mode-icon"
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M3 9.5c3-4 6 3 9 0s6-4 9 0M3 15.5c3-4 6 3 9 0s6-4 9 0" />
    </svg>
  );
}
