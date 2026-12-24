import { request } from "../request";
import type { InstallCard } from "./skillInstall";

/** One thing the person did while showing the Bot a job. */
export type ShowStep = {
  act:
    | "click"
    | "double_click"
    | "right_click"
    | "drag"
    | "type"
    | "key"
    | "open"
    | "back"
    | "forward"
    | "reload"
    | "tab"
    | "close_tab";
  role: string;
  /** What it was done to, as the page calls it; the key, or the address. */
  name: string;
  /** Where a drag ended. */
  to: string;
  /** The page or the program. */
  place: string;
  /** What was typed; `null` when it is not written down. */
  text: string | null;
  /** Something was typed that is not written down (a password). */
  hidden: boolean;
};

export type Showing = { on: boolean; steps: ShowStep[]; full: boolean };

/** `/api/threads/{id}/show`: the person does a job once in the Bot's picture, and the Bot learns it. */
export const showApi = {
  now: (thread: number) => request<Showing>("GET", `/threads/${thread}/show`),
  /** Take the picture over and write down what is done: on the screen of `machine`, or in the Bot's browser. */
  start: (thread: number, machine?: number) =>
    request<Showing>("PUT", `/threads/${thread}/show`, { machine }),
  stop: (thread: number) =>
    request<Showing>("DELETE", `/threads/${thread}/show`),
  /** The draft of the skill made of the steps numbered in `keep`. */
  learn: (thread: number, goal: string, keep: number[]) =>
    request<InstallCard>("POST", `/threads/${thread}/show/learn`, {
      goal,
      keep,
    }),
};
