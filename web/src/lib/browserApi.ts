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
  profiles: BrowserProfile[];
};

/** `/api/browser`: profiles and which Bots may use them. */
export const browserApi = {
  overview: () => request<BrowserOverview>("GET", "/browser"),
  create: (name: string) =>
    request<BrowserProfile>("POST", "/browser/profiles", { name }),
  assign: (id: number, bots: number[]) =>
    request<{ ok: boolean }>("PUT", `/browser/profiles/${id}/bots`, { bots }),
};
