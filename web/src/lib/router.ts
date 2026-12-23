import { useSyncExternalStore } from "react";

/** Hash routes: `#/` is the chat shell, `#/chat/<botId>[/<threadId>[/<seq>]]` a Bot's chat (a thread, scrolled to a message), `#/manage/<item>[/<sub>[/<tab>]]` the settings. */
export type Route =
  | {
      page: "chat";
      view: string;
      bot?: number;
      thread?: number;
      seq?: number;
      /** The note of `#/memory/<id>`. */
      note?: number;
      /** The Bot of `#/memory/bot/<id>`. */
      memoryBot?: number;
      /** `#/memory/map[/<id>,<id>…]`: the memory map, with these notes lit up (FR-mem-30). */
      memoryMap?: number[];
      /** The workflow of `#/automation/<id>`. */
      flow?: number;
      /** The page id of `#/pages/<id>`. */
      pageId?: string;
      returnChat?: string;
      /** The conversation beside the canvas: `#/automation/<id>/chat/<bot>/<thread>` (FR-wf-22). */
      beside?: { bot: number; thread: number };
      /** `#/live/<thread>/<source>`: one picture of a conversation in a window of its own. */
      live?: { thread: number; source: string };
    }
  | {
      page: "manage";
      item: string;
      sub?: string;
      /** A tab of one thing's settings: `#/manage/bot/3/rules`. */
      tab?: string;
    };

/** The text of a `%`-escaped part; a malformed escape (`%` alone) reads as nothing instead of throwing. */
function unescaped(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return "";
  }
}

export function parseRoute(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean);
  if (parts[0] === "manage")
    return {
      page: "manage",
      item: parts[1] ?? "bot",
      sub: parts[2],
      tab: parts[3],
    };
  if (parts[0] === "chat") {
    const id = (s?: string) => {
      const n = Number(s);
      return Number.isInteger(n) && n > 0 ? n : undefined;
    };
    const bot = id(parts[1]);
    const thread = bot === undefined ? undefined : id(parts[2]);
    const seq = thread === undefined ? undefined : id(parts[3]);
    return { page: "chat", view: "chat", bot, thread, seq };
  }
  if (parts[0] === "live") {
    const thread = Number(parts[1]);
    const source = unescaped(parts[2] ?? "");
    const ok = Number.isInteger(thread) && thread > 0 && source !== "";
    return {
      page: "chat",
      view: "live",
      live: ok ? { thread, source } : undefined,
    };
  }
  if (parts[0] === "memory" && parts[1] === "map") {
    const lit = (parts[2] ?? "")
      .split(",")
      .map(Number)
      .filter((n) => Number.isInteger(n) && n > 0);
    return { page: "chat", view: "memory", memoryMap: lit };
  }
  if (parts[0] === "memory") {
    // `#/memory/bot/<id>`: that Bot's own notes; `#/memory/<id>`: one note
    const ofBot = parts[1] === "bot";
    const n = Number(ofBot ? parts[2] : parts[1]);
    const id = Number.isInteger(n) && n > 0 ? n : undefined;
    return ofBot
      ? { page: "chat", view: "memory", memoryBot: id }
      : { page: "chat", view: "memory", note: id };
  }
  if (parts[0] === "automation") {
    const id = (x?: string) => {
      const n = Number(x);
      return Number.isInteger(n) && n > 0 ? n : undefined;
    };
    const flow = id(parts[1]);
    const bot = id(parts[3]);
    const thread = id(parts[4]);
    const beside =
      flow && parts[2] === "chat" && bot && thread
        ? { bot, thread }
        : undefined;
    return beside
      ? { page: "chat", view: "automation", flow, beside }
      : { page: "chat", view: "automation", flow };
  }
  if (parts[0] === "pages") {
    const pageId = parts[1] ? unescaped(parts[1]) : undefined;
    if (
      pageId &&
      parts[2] === "chat" &&
      /^[1-9]\d*$/.test(parts[3] ?? "") &&
      (parts[4] === undefined || /^[1-9]\d*$/.test(parts[4]))
    ) {
      return {
        page: "chat",
        view: "pages",
        pageId,
        returnChat: `#/${parts.slice(2, 5).join("/")}`,
      };
    }
    return pageId
      ? { page: "chat", view: "pages", pageId }
      : { page: "chat", view: "pages" };
  }
  return { page: "chat", view: parts[0] ?? "" };
}

function subscribe(cb: () => void) {
  window.addEventListener("hashchange", cb);
  return () => window.removeEventListener("hashchange", cb);
}

const snapshot = () => window.location.hash;

export function useRoute(): Route {
  return parseRoute(useSyncExternalStore(subscribe, snapshot));
}

export function go(hash: string) {
  window.location.hash = hash;
}

/** Change the address without adding a history entry. */
export function replace(hash: string) {
  window.location.replace(hash);
}
