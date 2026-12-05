/** SayAI brand mark (assets/brand/sayai-logo.svg). */
const MARK =
  "m86.266 13.734c-6.4805 0-11.734 5.2539-11.734 11.73v0.003906 11.73c-0.003906 3.5352-2.8672 6.3984-6.4023 6.3984-3.5312-0.003906-6.3945-2.8633-6.3984-6.3984l0.003906-23.465c0-6.4805-5.2539-11.734-11.734-11.734s-11.734 5.2539-11.734 11.734v23.465c0.003906 3.5352-2.8633 6.4023-6.3984 6.4023-3.5352 0.003907-6.4023-2.8633-6.4023-6.3984v-0.007813l0.003906-11.727c0.058594-6.4805-5.1445-11.781-11.625-11.844-6.4805-0.058594-11.785 5.1445-11.844 11.625v0.21875 49.066c-0.058594 6.4805 5.1445 11.781 11.625 11.844 6.4805 0.054688 11.781-5.1484 11.844-11.629v-0.21875-11.73c0.003906-3.5352 2.8672-6.3984 6.4023-6.3984 3.5312 0.003906 6.3945 2.8633 6.3984 6.3984v23.469c-0.003906 6.4766 5.25 11.73 11.73 11.73s11.734-5.2539 11.734-11.734v-23.465c0.003906-3.5352 2.8672-6.3984 6.4023-6.3984 3.5312 0.003906 6.3945 2.8633 6.3984 6.3984v11.734c-0.058594 6.4805 5.1445 11.781 11.625 11.844 6.4766 0.054688 11.781-5.1484 11.84-11.629v-0.21484-49.066c0-6.4805-5.2539-11.734-11.734-11.734 0.003906 0 0 0 0 0z";

/** The SayAI mark in the primary colour plus the wordmark (UI_SPEC §1). */
export function Logo({ withWordmark = true }: { withWordmark?: boolean }) {
  return (
    <span className="inline-flex items-center gap-2 text-text">
      <svg
        viewBox="-1 0 102 100"
        width="22"
        height="22"
        role="img"
        aria-label={withWordmark ? undefined : "SayAI"}
        aria-hidden={withWordmark ? true : undefined}
        className="text-primary"
      >
        <path fill="currentColor" d={MARK} />
      </svg>
      {withWordmark && <span className="text-lg font-semibold tracking-tight">SayAI</span>}
    </span>
  );
}
