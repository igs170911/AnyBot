import { request } from "../request";
import type { Watch } from "./flows";
import type { ScheduleState } from "./schedule";

/** The last look at a watched page. */
export type LastLook = Watch & {
  checked_ms: number;
  /** When a change last started a run. */
  changed_ms: number | null;
  /** Why it could not be read (`@i18n:` text), else empty. */
  why: string;
};

/** What a page shows now: the first lines that count, and how many there are. */
export type Look = { lines: string[]; total: number };

/** `/api/flows/{id}/watch`: a workflow that watches a web page. */
export const flowWatchApi = {
  last: (id: number) =>
    request<{ last: LastLook | null; schedule: ScheduleState | null }>(
      "GET",
      `/flows/${id}/watch`,
    ),
  /** 「現在看一次」: nothing is kept and nothing runs. */
  look: (watch: Watch) => request<Look>("POST", "/flows/watch/look", watch),
};
