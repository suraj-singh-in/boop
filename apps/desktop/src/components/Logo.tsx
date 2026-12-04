/**
 * Placeholder SayAI mark: a speech wave in the primary colour plus the wordmark.
 * SayAI's own identity (UI_SPEC §1) — not derived from the reference design's logo.
 */
export function Logo({ withWordmark = true }: { withWordmark?: boolean }) {
  return (
    <span className="inline-flex items-center gap-2 text-text">
      <svg
        viewBox="0 0 24 24"
        width="22"
        height="22"
        role="img"
        aria-label={withWordmark ? undefined : "SayAI"}
        aria-hidden={withWordmark ? true : undefined}
        className="text-primary"
      >
        <rect x="2" y="9" width="3" height="6" rx="1.5" fill="currentColor" />
        <rect x="7" y="5" width="3" height="14" rx="1.5" fill="currentColor" />
        <rect x="12" y="2" width="3" height="20" rx="1.5" fill="currentColor" />
        <rect x="17" y="7" width="3" height="10" rx="1.5" fill="currentColor" />
      </svg>
      {withWordmark && <span className="text-lg font-semibold tracking-tight">SayAI</span>}
    </span>
  );
}
