/** Which first-use tips this device has seen, and which one to show next. */

export type TipId = "reply" | "send";

const KEY = "anybot.tips.seen";

/** Kept in memory too, so without storage a tip still shows at most once per page load. */
const memory = new Set<string>();

function stored(): string[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export function hasSeen(id: TipId): boolean {
  return memory.has(id) || stored().includes(id);
}

export function markSeen(id: TipId) {
  memory.add(id);
  try {
    localStorage.setItem(KEY, JSON.stringify([...new Set([...stored(), id])]));
  } catch {
    // storage unavailable: the in-memory flag still holds for this page load
  }
}

/** Forget everything (tests). */
export function resetSeen() {
  memory.clear();
  try {
    localStorage.removeItem(KEY);
  } catch {
    // nothing stored
  }
}

export type Facts = {
  /** The pointer is over a Bot answer. */
  hovered: boolean;
  /** The open chat has at least one Bot answer. */
  hasAnswer: boolean;
  /** The reply tip had been dismissed before this page loaded. */
  replySeenBefore: boolean;
};

/** The tip to show now, if any: the second only on a later visit than the first. */
export function nextTip(f: Facts, seen: (id: TipId) => boolean): TipId | null {
  if (!seen("reply") && f.hovered) return "reply";
  if (f.replySeenBefore && !seen("send") && f.hasAnswer) return "send";
  return null;
}

export type Box = { left: number; right: number; top: number; bottom: number };

/**
 * Where a tip of `w`×`h` goes for an anchor box, kept `pad` inside the viewport:
 * in the empty space right of `beside` (the column the anchor is in) when there
 * is room, so it covers no text; otherwise under or over the anchor.
 */
export function placeTip(
  a: Box,
  size: { w: number; h: number },
  view: { w: number; h: number },
  beside: Box | null = null,
  pad = 12,
  gap = 10,
) {
  if (beside && beside.right + gap + size.w <= view.w - pad) {
    const cy = (a.top + a.bottom) / 2;
    const top = Math.max(Math.min(cy - size.h / 2, view.h - size.h - pad), pad);
    const arrow = Math.min(Math.max(cy - top, 16), size.h - 16);
    return { left: beside.right + gap, top, arrow, side: "right" as const };
  }
  const cx = (a.left + a.right) / 2;
  const left = Math.min(Math.max(cx - size.w / 2, pad), view.w - size.w - pad);
  const below = a.bottom + gap + size.h <= view.h - pad;
  const top = below ? a.bottom + gap : Math.max(a.top - gap - size.h, pad);
  const arrow = Math.min(Math.max(cx - left, 16), size.w - 16);
  return {
    left,
    top,
    arrow,
    side: below ? ("below" as const) : ("above" as const),
  };
}
