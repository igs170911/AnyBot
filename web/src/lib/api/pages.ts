import { request } from "../request";

export type PageSummary = {
  id: string;
  title: string;
  summary: string;
  bot_id: number | null;
  thread_id: number | null;
  version: number;
  pinned: boolean;
  created_ms: number;
  updated_ms: number;
};

export type PageVersionMeta = {
  version: number;
  title: string;
  created_ms: number;
};

export type PageDetail = PageSummary & {
  code: string;
  versions: PageVersionMeta[];
};

export type PageListFilter = {
  bot?: number;
  thread?: number;
  q?: string;
  limit?: number;
};

export const pagesApi = {
  list(filter: PageListFilter = {}): Promise<{ pages: PageSummary[] }> {
    const p = new URLSearchParams();
    if (filter.bot !== undefined) p.set("bot", String(filter.bot));
    if (filter.thread !== undefined) p.set("thread", String(filter.thread));
    if (filter.q) p.set("q", filter.q);
    if (filter.limit !== undefined) p.set("limit", String(filter.limit));
    const qs = p.toString();
    return request("GET", qs ? `/pages?${qs}` : "/pages");
  },

  get(id: string): Promise<PageDetail> {
    return request("GET", `/pages/${encodeURIComponent(id)}`);
  },

  create(body: {
    id?: string;
    title: string;
    summary?: string;
    code: string;
    bot_id?: number;
    thread_id?: number;
  }): Promise<PageDetail> {
    return request("POST", "/pages", body);
  },

  update(
    id: string,
    body: {
      title?: string;
      summary?: string;
      code?: string;
      pinned?: boolean;
    },
  ): Promise<PageDetail> {
    return request("PUT", `/pages/${encodeURIComponent(id)}`, body);
  },

  remove(id: string): Promise<{ ok: boolean }> {
    return request("DELETE", `/pages/${encodeURIComponent(id)}`);
  },

  restoreVersion(id: string, version: number): Promise<PageDetail> {
    return request(
      "POST",
      `/pages/${encodeURIComponent(id)}/versions/${version}/restore`,
      {},
    );
  },
};
