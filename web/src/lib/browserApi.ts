import { request } from "./request";

/** A browser profile as the manage page lists it. */
export type BrowserProfile = {
  id: number;
  name: string;
  created_ms: number;
  /** Ids of the Bots that may use it. */
  bots: number[];
};

export type BrowserOverview = {
  /** Whether a Chromium-family browser is installed on this machine. */
  available: boolean;
  /** Why the Bot's browser runs headless instead of on a screen of its own (`null`: it does not). */
  headless?: "no_screen" | null;
  /** Why the Bot's browser last refused to start (`null`: not blocked). */
  blocked?: "userns_blocked" | null;
  /** Whether the Bot can drive the person's own Chrome (`null`: no desktop here, it has a browser of its own). */
  person_chrome?: boolean | null;
  profiles: BrowserProfile[];
};

/** One thing a profile sent. */
export type BrowserPost = {
  id: number;
  profile_id: number;
  bot_id: number;
  thread_id: number;
  site: string;
  post_url: string;
  sent_url: string;
  text: string;
  created_ms: number;
};

/** What to look up in the post log; empty fields match everything. */
export type PostQuery = {
  bot?: number;
  site?: string;
  from?: number;
  to?: number;
};

/** `/api/browser`: profiles and which Bots may use them. */
export const browserApi = {
  overview: () => request<BrowserOverview>("GET", "/browser"),
  create: (name: string) =>
    request<BrowserProfile>("POST", "/browser/profiles", { name }),
  posts: (q: PostQuery) => {
    const p = new URLSearchParams();
    for (const [k, v] of Object.entries(q))
      if (v !== undefined && v !== "") p.set(k, String(v));
    const qs = p.toString();
    return request<{ posts: BrowserPost[] }>(
      "GET",
      `/browser/posts${qs ? `?${qs}` : ""}`,
    ).then((r) => r.posts);
  },
  assign: (id: number, bots: number[]) =>
    request<{ ok: boolean }>("PUT", `/browser/profiles/${id}/bots`, { bots }),
};
