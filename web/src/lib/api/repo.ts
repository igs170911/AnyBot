import { request } from "../request";

/** Where the git repository a conversation works in stands. */
export type RepoState = {
  /** null: on no branch. */
  branch: string | null;
  /** The branch a pull request goes into. */
  base: string | null;
  /** Files that are not committed, whoever changed them. */
  files: string[];
  /** First lines of the commits a pull request would hold, the newest first. */
  commits: string[];
  /** Commits that are not on GitHub yet. */
  unpushed: number;
  /** `owner/name`; null when it is not on GitHub. */
  github: string | null;
  /** Whether this is a copy for this conversation alone. */
  own: boolean;
};

export type Pull = {
  url: string;
  /** null: the branch is there, but `url` is only where a pull request can be opened. */
  number: number | null;
  state: "open" | "merged" | "closed" | "";
  checks: { passed: number; failed: number; pending: number };
  /** Why it could not be opened from here. */
  why: string;
};

export const repoApi = {
  state: (threadId: number) =>
    request<RepoState>("GET", `/threads/${threadId}/repo`),
  commit: (threadId: number, message: string, files: string[]) =>
    request<{ commit: string }>("POST", `/threads/${threadId}/repo/commit`, {
      message,
      files,
    }),
  /** null: nothing was sent to GitHub yet. */
  pull: (threadId: number) =>
    request<Pull | null>("GET", `/threads/${threadId}/repo/pull`),
  /** Send the commits to GitHub, and open a pull request unless there is one. */
  propose: (threadId: number, title: string, body: string) =>
    request<Pull>("POST", `/threads/${threadId}/repo/pull`, { title, body }),
};
