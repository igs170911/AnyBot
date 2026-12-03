import { useSyncExternalStore } from "react";
import { playChime, primeOnFirstGesture } from "./chime";
import { onServerEvent } from "./eventStream";
import { createSoundGate, soundCue, tabTitle } from "./notifyCore";

const KEY = "anybot.tab.alert";
const listeners = new Set<() => void>();
let unread = 0;
let baseTitle = "";
let pageTitle = "";

function stored(): boolean {
  try {
    return localStorage.getItem(KEY) !== "off";
  } catch {
    return true;
  }
}

let on = stored();

function apply() {
  document.title = tabTitle(baseTitle, on ? unread : 0);
  for (const l of listeners) l();
}

/**
 * What the tab is called while a chat is open (「對話標題 · Bot 名字」); `null`
 * puts the page's own title back. The unread count still goes in front.
 */
export function setBaseTitle(title: string | null) {
  baseTitle = title ?? pageTitle;
  apply();
}

/** The setting of 「這個分頁」: title count and a sound, for this device only. */
export function setTabAlert(next: boolean) {
  on = next;
  try {
    localStorage.setItem(KEY, next ? "on" : "off");
  } catch {
    // private mode: the choice lasts until the page closes
  }
  apply();
}

export function useTabAlert(): boolean {
  return useSyncExternalStore(
    (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    () => on,
  );
}

/**
 * A Bot finishing a task, or an approval card waiting, plays a soft chime
 * whether the tab is in front or in the background (several within one second
 * share one chime). While the tab is hidden each finished reply also adds to
 * the unread count in the title; coming back clears it. Returns the way to stop.
 */
export function startTabAlert(): () => void {
  baseTitle = document.title.replace(/^\(\d+\+?\)\s*/, "");
  pageTitle = baseTitle;
  const gate = createSoundGate(playChime);
  const unprime = primeOnFirstGesture();
  const stop = onServerEvent((e) => {
    const cue = soundCue(e.kind, e.body);
    if (!cue) return;
    if (on) gate(Date.now());
    if (cue === "done" && document.visibilityState === "hidden") {
      unread += 1;
      apply();
    }
  });
  const seen = () => {
    if (document.visibilityState === "visible" && unread > 0) {
      unread = 0;
      apply();
    }
  };
  document.addEventListener("visibilitychange", seen);
  window.addEventListener("focus", seen);
  apply();
  return () => {
    stop();
    unprime();
    document.removeEventListener("visibilitychange", seen);
    window.removeEventListener("focus", seen);
  };
}
