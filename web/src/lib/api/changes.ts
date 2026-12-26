import { request } from "../request";

/** One file a conversation changed in its project. */
export type ChangedFile = {
  path: string;
  /** What it was called, when it was renamed. */
  was: string | null;
  how: "added" | "deleted" | "renamed" | "changed";
  added: number;
  removed: number;
  /** The lines (`@@`, ` `, `+`, `-`); null when they are not text or too many. */
  patch: string | null;
};

export type ProjectChanges = {
  files: ChangedFile[];
  /** Files that changed but are not listed. */
  more: number;
};

/** What going back did, or would do. */
export type Rewound = {
  files: string[];
  /** Files changed by the person: they stay unless named. */
  yours: string[];
  /** To undo it by; null when nothing changed. */
  event: number | null;
};

/** Something wrong at one line of the changes, found by `/review`. */
export type ReviewMark = {
  /** To put it away by. */
  seq: number;
  path: string;
  /** Of the file as it was: the line is gone now. */
  gone: boolean;
  no: number;
  /** What the line said when it was marked. */
  code: string;
  text: string;
};

/** Since the conversation began, or only the last turn. */
export type Since = "start" | "turn";

export const changesApi = {
  changes: (threadId: number, since: Since) =>
    request<ProjectChanges>(
      "GET",
      `/threads/${threadId}/changes${since === "turn" ? "?since=turn" : ""}`,
    ),
  /** What the last `/review` marked and nobody has put away. */
  review: (threadId: number) =>
    request<ReviewMark[]>("GET", `/threads/${threadId}/review`),
  dropMark: (threadId: number, seq: number) =>
    request<void>("DELETE", `/threads/${threadId}/review/${seq}`),
  rewindPlan: (threadId: number, seq: number) =>
    request<Rewound>("GET", `/threads/${threadId}/rewind/${seq}`),
  rewind: (threadId: number, seq: number, also: string[]) =>
    request<Rewound>("POST", `/threads/${threadId}/rewind`, { seq, also }),
  undoRewind: (threadId: number, event: number) =>
    request<Rewound>("POST", `/threads/${threadId}/rewind/undo`, { event }),
};
