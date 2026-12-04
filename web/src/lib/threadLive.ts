import { request } from "./request";

/** What the Bot's picture can be: its browser tab, or the screen of a machine. */
export type LiveKind = "browser" | "screen";

/** One of the Bot's pictures: where it is, and whether the person drives it. */
export type LiveView = {
  machine: { id: number; name: string; is_host: boolean };
  taken: boolean;
};

/**
 * The Bot's pictures in a conversation: which it used last (`current`), and each one it has (`null`
 * when it has none). The page shows `current` first and may switch when both are there.
 */
export type ThreadLive = {
  current: LiveKind | "none";
  browser: LiveView | null;
  screen: LiveView | null;
};

/** `GET /api/threads/{id}/live`. */
export const threadLiveApi = {
  get: (thread: number) =>
    request<ThreadLive>("GET", `/threads/${thread}/live`),
};
