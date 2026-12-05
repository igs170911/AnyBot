import { t } from "../i18n";
import type { ServerEvent } from "./api";
import { codedText } from "./codedText";
import { onServerEvent } from "./eventStream";

/** A system notification the desktop shell shows; a click opens `url` (a `#/…` route). */
export type ShellNote = {
  title: string;
  body: string;
  url: string;
  tag: string;
};

/** What the desktop shell (`desktop/`, #250) puts on `window` for the host's page. */
export type ShellBridge = { notify(note: ShellNote): Promise<unknown> };

/** The desktop shell's bridge, when this page runs inside it. */
export function shellBridge(): ShellBridge | undefined {
  const b = (window as { anybotShell?: Partial<ShellBridge> }).anybotShell;
  return typeof b?.notify === "function" ? (b as ShellBridge) : undefined;
}

/** Running inside the desktop shell: system notifications need no https or push service. */
export function inShell(): boolean {
  return shellBridge() !== undefined;
}

/** A notice replayed after the page was away this long is old news: not shown. */
export const FRESH_MS = 2 * 60_000;

type Notice = {
  title?: unknown;
  body?: unknown;
  tag?: unknown;
  url?: unknown;
};

/** The words of a notice's body in this page's language (empty = the standard "done" line). */
export function noticeBody(body: string): string {
  return body ? codedText(body) : t("notify.doneBody");
}

/** Is the person looking at `url` right now (visible, focused, on that route)? */
function looking(url: string): boolean {
  return (
    document.visibilityState === "visible" &&
    document.hasFocus() &&
    location.hash === url
  );
}

/** The note to show for a `push.notice` event, or null (another kind, old, or already in view). */
export function noteFor(e: ServerEvent, now: number): ShellNote | null {
  if (e.kind !== "push.notice" || now - e.at_ms > FRESH_MS) return null;
  const n = (e.body ?? {}) as Notice;
  const url = typeof n.url === "string" ? n.url : "";
  if (url && looking(url)) return null;
  return {
    title: typeof n.title === "string" && n.title ? n.title : "AnyBot",
    body: noticeBody(typeof n.body === "string" ? n.body : ""),
    url,
    tag: typeof n.tag === "string" ? n.tag : "",
  };
}

/**
 * In the desktop shell, every `push.notice` the server writes (the same moments
 * it pushes to phones: a Bot finished, asks, waits for approval) becomes a
 * system notification, except for the conversation in view. Returns the way to stop.
 */
export function startShellNotices(): () => void {
  const bridge = shellBridge();
  if (!bridge) return () => {};
  return onServerEvent((e) => {
    const note = noteFor(e, Date.now());
    if (note) bridge.notify(note).catch(() => {});
  });
}
