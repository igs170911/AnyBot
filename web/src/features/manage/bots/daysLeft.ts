const DAY_MS = 86_400_000;

/** Whole days (rounded up, at least 1) before a deleted Bot is removed for good. */
export function daysLeft(purgeAtMs: number, now: number): number {
  return Math.max(1, Math.ceil((purgeAtMs - now) / DAY_MS));
}
