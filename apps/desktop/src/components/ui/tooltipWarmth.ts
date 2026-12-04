/** When the last tooltip closed; moving to a neighbour within the window skips the delay. */
let lastHiddenAt = 0;
const INSTANT_WINDOW_MS = 400;

export function tooltipIsWarm(now: number = Date.now()): boolean {
  return now - lastHiddenAt < INSTANT_WINDOW_MS;
}

export function markTooltipHidden(now: number = Date.now()): void {
  lastHiddenAt = now;
}

/** Tests: forget the last closed tooltip. */
export function resetTooltipWarmth(): void {
  lastHiddenAt = 0;
}
