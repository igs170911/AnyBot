import { request } from "./request";

/** What the Bot's picture can be: its browser tab, or the screen of a machine. */
export type LiveKind = "browser" | "screen";

/** One of the Bot's pictures: where it is, and whether the person drives it. */
export type LiveView = {
  machine: { id: number; name: string; is_host: boolean };
  taken: boolean;
  /** The browser only: the person can open its page in their own window on this computer (#550). */
  desktop?: boolean;
  /** The browser only: its page is open in the person's own window now. */
  own_window?: boolean;
};

/** One picture the conversation could show: its browser, or the screen of a machine; `reason` is why it cannot be looked at. */
export type LiveSource = {
  /** `browser`, or `screen:<machine id>`. */
  id: string;
  kind: LiveKind;
  machine?: { id: number; name: string; is_host: boolean };
  ok: boolean;
  /** `no_browser`, `offline`, `no_screen`, or the screen tool's own code (`permission`, ...). */
  reason?: string | null;
  params?: Record<string, unknown> | null;
};

/**
 * The Bot's pictures in a conversation: which it used last (`current`), and each one it has (`null`
 * when it has none). The page shows `current` first and may switch when both are there.
 */
export type ThreadLive = {
  current: LiveKind | "none";
  browser: LiveView | null;
  screen: LiveView | null;
  /** Every picture of this conversation, the ones that cannot be looked at included. */
  sources: LiveSource[];
};

/** `GET /api/threads/{id}/live`. */
export const threadLiveApi = {
  get: (thread: number) =>
    request<ThreadLive>("GET", `/threads/${thread}/live`),
};
