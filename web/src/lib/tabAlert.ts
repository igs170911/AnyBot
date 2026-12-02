import { useSyncExternalStore } from "react";
import { onServerEvent } from "./eventStream";
import { createSoundGate, tabTitle } from "./notifyCore";

const KEY = "anybot.tab.alert";
const listeners = new Set<() => void>();
let unread = 0;
let baseTitle = "";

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

function beep() {
  try {
    const Ctx = window.AudioContext;
    const ctx = new Ctx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = 880;
    gain.gain.setValueAtTime(0.12, ctx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.25);
    osc.connect(gain).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.25);
    osc.onended = () => void ctx.close();
  } catch {
    // no audio here: the title count still works
  }
}

/**
 * While the tab is hidden, each finished reply adds to the unread count in the
 * title and plays a short sound (replies within one second share one sound).
 * Coming back to the tab clears the count. Returns the way to stop.
 */
export function startTabAlert(): () => void {
  baseTitle = document.title.replace(/^\(\d+\+?\)\s*/, "");
  const gate = createSoundGate(beep);
  const stop = onServerEvent((e) => {
    const body = e.body as { reason?: string } | null;
    if (e.kind !== "turn.ended" || body?.reason !== "done") return;
    if (document.visibilityState !== "hidden") return;
    unread += 1;
    if (on) gate(Date.now());
    apply();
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
    document.removeEventListener("visibilitychange", seen);
    window.removeEventListener("focus", seen);
  };
}
