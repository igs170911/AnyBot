import { useMemo, useSyncExternalStore } from "react";
import { api, type ServerEvent } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { canvasBeside } from "../../lib/flowBeside";
import type { PendingMessage } from "./chatModel";

/**
 * What the person sent and the server has not confirmed yet, for every
 * conversation. It lives outside the chat view and in this browser, so a
 * message that did not go out is still there, with 「重送」, after switching
 * conversations or loading the page again (INV-chat-1).
 */
type Letter = PendingMessage & {
  /** `bot:3` while the Bot's latest thread is still being looked up. */
  to: string;
  /** Not tried yet: it goes out by itself once the conversation is read. */
  waiting?: boolean;
};

const KEY = "anybot.chat.unsent";
/** A browser that never gets through must not fill its storage. */
const KEEP = 100;

const toThread = (id: number) => `thread:${id}`;
const toBot = (id: number) => `bot:${id}`;
const where = (bot: number, thread?: number) =>
  thread === undefined ? toBot(bot) : toThread(thread);

let letters: Letter[] = [];
let untap: (() => void) | null = null;
const listeners = new Set<() => void>();

function stored(): Letter[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v)
      ? v.filter(
          (l) =>
            typeof l?.clientId === "string" &&
            typeof l.text === "string" &&
            typeof l.to === "string",
        )
      : [];
  } catch {
    return [];
  }
}

/** Only this message is changed in the storage: another tab has its own there. */
function store(clientId: string, l?: Letter) {
  const rest = stored().filter((o) => o.clientId !== clientId);
  try {
    const next = l && !l.sent ? [...rest, l].slice(-KEEP) : rest;
    if (next.length > 0) localStorage.setItem(KEY, JSON.stringify(next));
    else localStorage.removeItem(KEY);
  } catch {
    // storage full or blocked: it is still kept until the page is closed
  }
}

function set(next: Letter[]) {
  letters = next;
  if (next.length > 0) untap ??= onServerEvent(arrived);
  else {
    untap?.();
    untap = null;
  }
  for (const l of listeners) l();
}

/** The message is in the conversation now, whichever one is open. */
function arrived(ev: ServerEvent) {
  if (ev.client_id === null) return;
  if (ev.kind === "chat.user" || ev.kind === "interject.queued")
    discard(ev.client_id);
}

function change(clientId: string, p: Partial<Letter>) {
  const l = letters.find((o) => o.clientId === clientId);
  if (!l) return;
  const next = { ...l, ...p };
  store(clientId, next);
  set(letters.map((o) => (o === l ? next : o)));
}

export function discard(clientId: string) {
  store(clientId);
  if (letters.some((l) => l.clientId === clientId))
    set(letters.filter((l) => l.clientId !== clientId));
}

/** Keep a message until its conversation is read (`postWaiting`). */
export function keep(
  bot: number,
  thread: number | undefined,
  m: PendingMessage,
) {
  const l = { ...m, to: where(bot, thread), waiting: true };
  store(l.clientId, l);
  set([...letters, l]);
}

/** Send one, first or again: the server keeps a `clientId` once however often it comes. */
export async function post(thread: number, clientId: string) {
  const m = letters.find((l) => l.clientId === clientId);
  if (!m) return;
  change(clientId, { to: toThread(thread), failed: false, waiting: false });
  try {
    const r = await api.sendMessage(
      thread,
      clientId,
      m.text,
      m.mode,
      (m.files ?? []).map((f) => f.id),
      canvasBeside(),
      Boolean(m.voice),
    );
    // shown until its event arrives, so there is no gap or flicker
    if (r.duplicate) discard(clientId);
    else change(clientId, { sent: true });
  } catch {
    change(clientId, { failed: true });
  }
}

/** The conversation is read: what waited for it goes out, in order. */
export function postWaiting(bot: number, thread: number) {
  for (const l of letters)
    if (l.waiting && here(l, bot, thread)) void post(thread, l.clientId);
}

/** The conversation cannot be read: what waits says so. */
export function failWaiting(bot: number, thread?: number) {
  for (const l of letters)
    if (l.waiting && here(l, bot, thread)) change(l.clientId, { failed: true });
}

/** 「重送」 before the conversation could be read: it waits again. */
export const waitAgain = (clientId: string) =>
  change(clientId, { waiting: true, failed: false });

/** Leaving before the conversation was read: what waited goes out all the same. */
export function leave(thread: number) {
  for (const l of letters)
    if (l.waiting && !l.failed && l.to === toThread(thread))
      void post(thread, l.clientId);
}

/**
 * A conversation is opened: bring back what an earlier page left unsent, and
 * let go of what the server said it has (it is in the history now).
 * `same` when the Bot's latest thread was just looked up for this view.
 */
export function enter(bot: number, thread: number | undefined, same: boolean) {
  const known = new Set(letters.map((l) => l.clientId));
  const old = stored()
    .filter((l) => !known.has(l.clientId))
    .map((l) => ({ ...l, failed: true, waiting: false }));
  const next = [...old, ...letters]
    .filter((l) => !(l.sent && here(l, bot, thread)))
    .map((l) => {
      if (thread === undefined || l.to !== toBot(bot)) return l;
      const moved = { ...l, to: toThread(thread) };
      // written for whichever thread was the latest then: the person says if this is it
      if (!same) Object.assign(moved, { failed: true, waiting: false });
      store(l.clientId, moved);
      return moved;
    });
  set(next);
}

const here = (l: Letter, bot: number, thread?: number) =>
  l.to === toBot(bot) || (thread !== undefined && l.to === toThread(thread));

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** The unconfirmed messages of the conversation on the screen. */
export function useOutbox(bot: number, thread?: number): PendingMessage[] {
  const all = useSyncExternalStore(subscribe, () => letters);
  return useMemo(
    () => all.filter((l) => here(l, bot, thread)),
    [all, bot, thread],
  );
}

/** Forget everything (tests). */
export function resetOutbox() {
  for (const l of letters) store(l.clientId);
  set([]);
}
