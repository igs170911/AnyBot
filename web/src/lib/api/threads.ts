import { errorText, offlineText } from "../apiError";
import type {
  AttachmentInfo,
  ChatThread,
  MessagesPage,
  ThreadPage,
} from "../chatTypes";
import { ApiError, request } from "../request";

export type SearchHit = {
  /** `title`: the thread's name matched, so there is no message to jump to. */
  kind: "title" | "message";
  bot_id: number;
  thread_id: number;
  thread_title: string;
  seq: number | null;
  snippet: string;
};

/** The whole prompt one step sent to the model: messages made of parts. */
export type StepPrompt = {
  step: number;
  messages: { role: string; parts: Record<string, unknown>[] }[];
};

export const threadsApi = {
  threadById: (id: number) => request<ChatThread>("GET", `/threads/${id}`),
  thread: (botId: number) =>
    request<ChatThread>("GET", `/bots/${botId}/thread`),
  stepPrompt: (threadId: number, seq: number) =>
    request<StepPrompt>("GET", `/threads/${threadId}/steps/${seq}/prompt`),
  stepResult: (threadId: number, seq: number) =>
    request<{ result: string }>(
      "GET",
      `/threads/${threadId}/steps/${seq}/result`,
    ),
  messages: (threadId: number, before?: number) =>
    request<MessagesPage>(
      "GET",
      `/threads/${threadId}/messages${before === undefined ? "" : `?before=${before}`}`,
    ),
  sendMessage: (
    threadId: number,
    clientId: string,
    text: string,
    mode: "queue" | "now",
    attachments: string[] = [],
    /** The workflow open on the canvas beside the chat (FR-wf-22). */
    canvas: number | null = null,
    /** Live voice chat turn: keep memory, omit tools and heavy visual markup. */
    voice = false,
  ) => {
    const body: Record<string, unknown> = {
      client_id: clientId,
      text,
      mode,
      attachments,
    };
    if (canvas !== null) body.canvas = canvas;
    if (voice) body.voice = true;
    return request<{ seq: number; queued: boolean; duplicate: boolean }>(
      "POST",
      `/threads/${threadId}/messages`,
      body,
    );
  },
  /** Keep a file on the server; it is sent with the next message by its id. */
  uploadAttachment: async (
    file: File,
    bot?: number,
  ): Promise<AttachmentInfo> => {
    let res: Response;
    try {
      res = await fetch(
        `/api/attachments?name=${encodeURIComponent(file.name)}${bot ? `&bot=${bot}` : ""}`,
        {
          method: "POST",
          credentials: "same-origin",
          headers: { "Content-Type": "application/octet-stream" },
          body: file,
        },
      );
    } catch {
      throw new ApiError(0, offlineText());
    }
    const data: unknown = await res.json().catch(() => null);
    if (!res.ok) {
      throw new ApiError(res.status, errorText(res.status, data));
    }
    return data as AttachmentInfo;
  },
  threads: (
    botId: number,
    archived: boolean,
    before: string | null,
    limit: number,
    /** Only a scheduled workflow's threads (true), none of them (false), or both (wiki 17 FR-sch-5). */
    scheduled?: boolean,
  ) =>
    request<ThreadPage>(
      "GET",
      `/bots/${botId}/threads?archived=${archived}&limit=${limit}${before ? `&before=${before}` : ""}${scheduled === undefined ? "" : `&scheduled=${scheduled}`}`,
    ),
  /** `project`: the folder it works in; without one, the Bot's own work folder. `own`: in a copy of it for this conversation alone. `draft`: words to begin with later. */
  createThread: (
    botId: number,
    project?: string | null,
    own = false,
    draft?: string,
  ) =>
    request<ChatThread>("POST", `/bots/${botId}/threads`, {
      ...(project ? { project, ...(own ? { own } : {}) } : {}),
      ...(draft ? { draft } : {}),
    }),
  updateThread: (id: number, patch: { title?: string; archived?: boolean }) =>
    request<ChatThread>("PUT", `/threads/${id}`, patch),
  deleteThread: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/threads/${id}`),
  undeleteThread: (id: number) =>
    request<ChatThread>("POST", `/threads/${id}/restore`),
  forkThread: (id: number, seq: number) =>
    request<ChatThread>("POST", `/threads/${id}/fork`, { seq }),
  draft: (id: number) =>
    request<{ text: string }>("GET", `/threads/${id}/draft`).then(
      (r) => r.text,
    ),
  saveDraft: (id: number, text: string) =>
    request<{ ok: boolean }>("PUT", `/threads/${id}/draft`, { text }),
  viewed: (id: number) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/viewed`, {}),
  /** Put an emoji on the answer that starts at `seq`, or take it off. */
  react: (id: number, seq: number, emoji: string, on: boolean) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/reactions`, {
      seq,
      emoji,
      on,
    }),
  markRead: (id: number, seq: number) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/read`, { seq }),
  /** Names and messages containing `q`; of one Bot, or of all when `bot` is missing. */
  search: (q: string, bot?: number) =>
    request<{ results: SearchHit[] }>(
      "GET",
      `/search?q=${encodeURIComponent(q)}${bot === undefined ? "" : `&bot=${bot}`}`,
    ).then((r) => r.results),
  stopThread: (threadId: number) =>
    request<{ stopped: boolean; returned: string[] }>(
      "POST",
      `/threads/${threadId}/stop`,
    ),
  /** `fallback`: start with the Bot's first fallback model. */
  regenerate: (threadId: number, fallback = false) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/regenerate${fallback ? "?fallback=true" : ""}`,
    ),
  resend: (threadId: number, fallback = false) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/resend${fallback ? "?fallback=true" : ""}`,
    ),
  cancelQueued: (threadId: number, seq: number) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/queue/${seq}/cancel`,
    ),
  promoteQueued: (threadId: number, seq: number) =>
    request<{ ok: boolean }>("POST", `/threads/${threadId}/queue/${seq}/now`),
};
