import { useCallback, useState, useSyncExternalStore } from "react";
import { inShell } from "./shell";

/** What the browser tells us about installing. */
export type InstallEnv = {
  secure: boolean;
  /** Already running as an installed app. */
  standalone: boolean;
  /** Chrome/Edge handed us a prompt we can show on a click. */
  hasPrompt: boolean;
  ios: boolean;
  desktopSafari: boolean;
};

/**
 * installed: nothing to offer. needs-https: plain http, nothing can be installed.
 * prompt: one click installs (Chrome, Edge). ios, safari: the person does it by hand,
 * we show how. manual: some other browser; point at its own menu.
 */
export type InstallState =
  | "installed"
  | "needs-https"
  | "prompt"
  | "ios"
  | "safari"
  | "manual";

export function installState(env: InstallEnv): InstallState {
  if (env.standalone) return "installed";
  if (!env.secure) return "needs-https";
  if (env.hasPrompt) return "prompt";
  if (env.ios) return "ios";
  if (env.desktopSafari) return "safari";
  return "manual";
}

/** The card in the rail shows only where we can really help, and until it is closed. */
export function cardVisible(state: InstallState, closed: boolean): boolean {
  return (
    !closed && (state === "prompt" || state === "ios" || state === "safari")
  );
}

/** The menu entry shows whenever the app is not installed yet. */
export function menuVisible(state: InstallState): boolean {
  return state !== "installed";
}

export function sniff(ua: string, platform: string, touchPoints: number) {
  const ios =
    /iPhone|iPad|iPod/.test(ua) || (platform === "MacIntel" && touchPoints > 1);
  const desktopSafari =
    !ios && /Macintosh/.test(ua) && !/Chrome|Chromium|Edg|Firefox/.test(ua);
  return { ios, desktopSafari };
}

type PromptEvent = Event & {
  prompt: () => Promise<void>;
  userChoice: Promise<{ outcome: string }>;
};

let deferred: PromptEvent | null = null;
let installed = false;
const listeners = new Set<() => void>();
const tell = () => {
  for (const l of listeners) l();
};

if (typeof window !== "undefined") {
  window.addEventListener("beforeinstallprompt", (e) => {
    e.preventDefault();
    deferred = e as PromptEvent;
    tell();
  });
  window.addEventListener("appinstalled", () => {
    deferred = null;
    installed = true;
    tell();
  });
}

/** Whether the page runs as an installed app. */
export function isStandalone(): boolean {
  return (
    installed ||
    // the desktop shell is already an app (#250)
    inShell() ||
    window.matchMedia("(display-mode: standalone)").matches ||
    (navigator as Navigator & { standalone?: boolean }).standalone === true
  );
}

function currentEnv(): InstallEnv {
  const standalone = isStandalone();
  return {
    secure: window.isSecureContext,
    standalone,
    hasPrompt: deferred !== null,
    ...sniff(navigator.userAgent, navigator.platform, navigator.maxTouchPoints),
  };
}

const subscribe = (fn: () => void) => {
  listeners.add(fn);
  return () => listeners.delete(fn);
};
const snapshot = () => installState(currentEnv());

const CLOSED_KEY = "anybot.installCard.closed";

function readClosed(): boolean {
  try {
    return localStorage.getItem(CLOSED_KEY) === "1";
  } catch {
    return false;
  }
}

/** Which instructions dialog is open, if any. */
export type InstallDialog = "https" | "ios" | "safari" | "manual" | null;

export function useInstall() {
  const state = useSyncExternalStore(subscribe, snapshot);
  const [closed, setClosed] = useState(readClosed);
  const [dialog, setDialog] = useState<InstallDialog>(null);
  const closeCard = useCallback(() => {
    setClosed(true);
    try {
      localStorage.setItem(CLOSED_KEY, "1");
    } catch {
      // private mode: the card just comes back next time
    }
  }, []);
  const start = useCallback(async () => {
    if (state === "prompt" && deferred) {
      const p = deferred;
      deferred = null;
      tell();
      await p.prompt();
      await p.userChoice.catch(() => undefined);
    } else if (state === "needs-https") setDialog("https");
    else if (state === "ios" || state === "safari" || state === "manual")
      setDialog(state);
  }, [state]);
  return {
    state,
    showCard: cardVisible(state, closed),
    showMenu: menuVisible(state),
    closeCard,
    start,
    dialog,
    closeDialog: () => setDialog(null),
  };
}
