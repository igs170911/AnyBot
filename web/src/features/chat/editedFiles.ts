import type { StepLine } from "../../lib/chatTypes";

/** A file the Bot wrote or changed this turn, by its path inside the work folder. */
export type Edited = { path: string; created: boolean };

/** Most cards shown before 「還有 N 個」. */
export const EDITED_LIMIT = 6;

/** `./a//b` as `a/b`; null when the path is not inside the work folder (absolute, `..`, or the folder itself). */
export function inWorkDir(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const p = raw.replaceAll("\\", "/");
  if (p.startsWith("/") || /^[A-Za-z]:/.test(p)) return null;
  const parts = p.split("/").filter((s) => s !== "" && s !== ".");
  if (parts.length === 0 || parts.includes("..")) return null;
  return parts.join("/");
}

/** What `send_file` was asked for, when it names a place inside the work folder. */
function sentPaths(steps: StepLine[]): Set<string> {
  const out = new Set<string>();
  for (const s of steps) {
    if (s.name !== "send_file" || s.state !== "done") continue;
    const p = inWorkDir((s.args as { path?: unknown } | null)?.path);
    if (p) out.add(p);
  }
  return out;
}

/**
 * The files the finished edits of a turn touched, once each, in order of first touch.
 * One that was created by any of its edits counts as new; one also handed over with
 * `send_file` (same path) is left out, its card is the send_file one. Data without a
 * path inside the work folder (old steps, files elsewhere) gives no card.
 */
export function editedFiles(steps: StepLine[] | undefined): Edited[] {
  const list = steps ?? [];
  const sent = sentPaths(list);
  const seen = new Map<string, Edited>();
  for (const s of list) {
    if (s.state !== "done" || s.detail?.kind !== "diff") continue;
    const path = inWorkDir(s.detail.path);
    if (!path || sent.has(path)) continue;
    const had = seen.get(path);
    if (had) had.created ||= s.detail.created === true;
    else seen.set(path, { path, created: s.detail.created === true });
  }
  return [...seen.values()];
}
