import { useSyncExternalStore } from "react";
import { t } from "../i18n";
import { ApiError } from "../lib/api";

/**
 * One toast: 「已儲存」 for a success, the reason a save failed with a retry,
 * or something just done that can be taken back (「已刪除 …　復原」).
 */
export type ToastItem = {
  id: number;
  kind: "saved" | "error";
  text: string;
  retry?: () => void;
  undo?: () => void;
  /** Goes to where it can be put right: 「打開」. */
  open?: () => void;
};

let items: ToastItem[] = [];
let next = 1;
const listeners = new Set<() => void>();
const timers = new Map<number, ReturnType<typeof setTimeout>>();

const SAVED_MS = 2200;
const ERROR_MS = 8000;
const UNDO_MS = 10_000;
/** At most this many 「復原」 at once; the oldest goes first. */
const UNDOS = 3;

function publish(list: ToastItem[]) {
  items = list;
  for (const l of listeners) l();
}

export function dismissToast(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
  publish(items.filter((t) => t.id !== id));
}

function show(t: Omit<ToastItem, "id">, ms: number) {
  // one toast at a time, but a 「復原」 is the only way back from a delete
  // that did not ask: what comes after it must not take it away
  let undos = t.undo ? 1 : 0;
  for (const old of items)
    if (!old.undo || ++undos > UNDOS) dismissToast(old.id);
  const id = next++;
  publish([{ ...t, id }, ...items]);
  timers.set(
    id,
    setTimeout(() => dismissToast(id), ms),
  );
}

/** The words of a failure, for 「沒存上：原因」. */
export function reasonOf(err: unknown): string {
  if (err instanceof ApiError) return err.message || t("ui.toast.rejected");
  if (err instanceof TypeError) return t("ui.toast.unreachable");
  if (err instanceof Error && err.message) return err.message;
  return typeof err === "string" && err ? err : t("ui.toast.unreachable");
}

export const toast = {
  saved: (what?: string) =>
    show(
      {
        kind: "saved",
        text: what ? t("ui.toast.savedWhat", { what }) : t("ui.toast.saved"),
      },
      SAVED_MS,
    ),
  failed: (reason: string, retry?: () => void) =>
    show(
      { kind: "error", text: t("ui.toast.failed", { reason }), retry },
      ERROR_MS,
    ),
  /** Something that is not a save went wrong: the text as it is. */
  problem: (text: string, retry?: () => void) =>
    show({ kind: "error", text, retry }, ERROR_MS),
  /** Something waits for an answer somewhere else: 「…　打開」. */
  waiting: (text: string, open: () => void) =>
    show({ kind: "error", text, open }, UNDO_MS),
  /** Something done that is not a save: 「已刪除 2 個」. */
  done: (text: string) => show({ kind: "saved", text }, SAVED_MS),
  /** Something done that can be taken back: 「已刪除 Ann　復原」. */
  undoable: (text: string, undo: () => void) =>
    show({ kind: "saved", text, undo }, UNDO_MS),
};

/**
 * Run a save and toast the result. Resolves to the value, or undefined when
 * it failed (the toast then offers a retry that runs the same save again).
 * `what` names the change: 「已儲存：模型改成 Claude Code」.
 */
export async function saving<T>(
  run: () => Promise<T>,
  what?: string,
): Promise<T | undefined> {
  try {
    const v = await run();
    toast.saved(what);
    return v;
  } catch (err) {
    toast.failed(reasonOf(err), () => void saving(run, what));
    return undefined;
  }
}

/**
 * `saving` for a switch that moves at once: `show` puts the new value on the
 * screen, `back` the old one when the save failed (a retry shows it again).
 */
export function savingShown<T>(
  run: () => Promise<T>,
  { show, back }: { show: () => void; back: () => void },
  what?: string,
): Promise<T | undefined> {
  return saving(async () => {
    show();
    try {
      return await run();
    } catch (err) {
      back();
      throw err;
    }
  }, what);
}

export function currentToasts(): ToastItem[] {
  return items;
}

export function resetToasts() {
  for (const id of timers.keys()) clearTimeout(timers.get(id));
  timers.clear();
  publish([]);
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useToasts(): ToastItem[] {
  return useSyncExternalStore(subscribe, currentToasts);
}
