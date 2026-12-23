import { t } from "../i18n";
/** What decides whether system notifications can be turned on here. */
export type NotifyEnv = {
  /** https or localhost: the only places the browser allows push. */
  secure: boolean;
  ios: boolean;
  /** Running as an installed app. */
  standalone: boolean;
  /** The browser has service workers, push and notifications. */
  supported: boolean;
  permission: NotificationPermission;
  /** This device has a push subscription saved on the server. */
  subscribed: boolean;
  /** Inside the desktop shell (#250): it shows system notifications itself. */
  shell?: boolean;
};

/**
 * http: nothing works, ask for https. ios-install: iPhone only pushes from the home screen.
 * unsupported: this browser cannot. blocked: the person said no in the browser.
 * on / off: the switch. app: the desktop shell shows them, always on.
 */
export type NotifyState =
  | "app"
  | "http"
  | "ios-install"
  | "unsupported"
  | "blocked"
  | "off"
  | "on";

export function notifyState(env: NotifyEnv): NotifyState {
  if (env.shell) return "app";
  if (!env.secure) return "http";
  if (env.ios && !env.standalone) return "ios-install";
  if (!env.supported) return "unsupported";
  if (env.permission === "denied") return "blocked";
  return env.subscribed && env.permission === "granted" ? "on" : "off";
}

/** The right-hand text of 「通知」 in the 「你」 menu. */
export function stateLabel(state: NotifyState): string {
  return state === "on" || state === "app"
    ? t("lib.notifyOn")
    : t("lib.notifyOff");
}

/** The page title with the unread count in front, like `(3) AnyBot`. */
export function tabTitle(base: string, unread: number): string {
  return unread > 0 ? `(${unread > 99 ? "99+" : unread}) ${base}` : base;
}

/**
 * What a live event is worth a sound for: `done` when a Bot finished a task,
 * `approve` when an approval card or a question card is waiting. Streamed text and steps are not.
 */
export function soundCue(
  kind: string,
  body: unknown,
): "done" | "approve" | null {
  if (kind === "gate.asked") return "approve";
  // the Bot asks a question: the user is needed just the same
  if (
    kind === "loop.paused" &&
    (body as { kind?: string } | null)?.kind === "ask"
  )
    return "approve";
  const reason = (body as { reason?: string } | null)?.reason;
  return kind === "turn.ended" && reason === "done" ? "done" : null;
}

/**
 * A short sound for each new reply, but replies less than `gapMs` after the
 * last sound that played share it.
 */
export function createSoundGate(play: () => boolean | undefined, gapMs = 1000) {
  let last = Number.NEGATIVE_INFINITY;
  return (now: number): boolean => {
    if (now - last < gapMs) return false;
    // a sound the page was not allowed to make does not hold up the next one
    const played = play() !== false;
    if (played) last = now;
    return played;
  };
}

/** A line for the device subtitle, e.g. `Mac · Chrome（已安裝成 App）`. */
export function deviceLabel(
  ua: string,
  standalone: boolean,
  unknown = t("lib.thisDevice"),
): string {
  const os = /iPad/.test(ua)
    ? "iPad"
    : /iPhone|iPod/.test(ua)
      ? "iPhone"
      : /Android/.test(ua)
        ? "Android"
        : /Macintosh|Mac OS/.test(ua)
          ? "Mac"
          : /Windows/.test(ua)
            ? "Windows"
            : /Linux/.test(ua)
              ? "Linux"
              : unknown;
  const browser = /Edg(A|iOS)?\//.test(ua)
    ? "Edge"
    : /Firefox\/|FxiOS/.test(ua)
      ? "Firefox"
      : /Chrome\/|CriOS/.test(ua)
        ? "Chrome"
        : /Safari\//.test(ua)
          ? "Safari"
          : t("lib.browser");
  return `${os} · ${browser}${standalone ? t("lib.installedAsApp") : ""}`;
}
