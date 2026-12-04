import { request } from "./request";

/** The Bot's picture in a conversation: its browser tab or a machine's screen, whichever it used last. */
export type ThreadLive = {
  kind: "browser" | "screen" | "none";
  machine: { id: number; name: string; is_host: boolean } | null;
  /** The person is driving it. */
  taken: boolean;
};

/** `GET /api/threads/{id}/live`. */
export const threadLiveApi = {
  get: (thread: number) =>
    request<ThreadLive>("GET", `/threads/${thread}/live`),
};
