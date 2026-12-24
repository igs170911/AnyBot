import { request } from "./request";

export type LiveState = {
  live: boolean;
  url?: string;
  title?: string;
  /** The person is driving the tab. */
  taken?: boolean;
  /** The tab is on another machine than the host. */
  away?: boolean;
  /** Why the address the person typed last was not opened (`@i18n:…`), until they steer again. */
  refused?: string | null;
  /** Every tab of the conversation, the one shown marked. */
  tabs?: LiveTab[];
};

export type LiveTab = {
  id: string;
  title: string;
  url: string;
  current: boolean;
};

/** The live view's socket of a thread's browser tab (the screencast runs only while it is open). */
export const browserLivePath = (threadId: number) =>
  `/api/threads/${threadId}/browser/live`;

/** `/api/threads/{id}/browser/taken`: take the tab over, or hand it back. */
export const browserLiveApi = {
  take: (thread: number, taken: boolean) =>
    request<{ taken: boolean }>("PUT", `/threads/${thread}/browser/taken`, {
      taken,
    }),
};
