import { request } from "./request";

/** What the live view of a machine's screen says about it (a `state` message). */
export type ScreenState = {
  id: number;
  machine?: string;
  is_host?: boolean;
  online?: boolean;
  /** The machine has a screen at all. */
  screen: boolean;
  /** The screen tool works there (FR-scr-24); when not, `code` says why. */
  ready?: boolean;
  code?: string;
  params?: Record<string, unknown> | null;
  /** The Bot (and conversation) that has the screen now. */
  holder?: { bot: number; thread: number; name: string } | null;
  /** Why the hand cannot send the video of its screen (it says so itself). */
  stream_error?: string | null;
  /** The person is driving it. */
  taken?: boolean;
};

/** For conversation `thread`: the server shows a Bot's own desktop when that is where it works. */
export const screenViewer = (thread?: number) =>
  thread ? `?thread=${thread}` : "";

/** The same for its video; `again`: a line that broke is made again (that does not wake a screen that sleeps). */
export const videoViewer = (thread?: number, again?: boolean) => {
  const q = new URLSearchParams();
  if (thread) q.set("thread", String(thread));
  if (again) q.set("again", "true");
  return q.size ? `?${q}` : "";
};

/** The live view's socket of a machine's screen (the server looks at the screen only while it is open). */
export const screenLivePath = (machine: number, thread?: number) =>
  `/api/machines/${machine}/screen/live${screenViewer(thread)}`;

/** `/api/machines/{id}/screen/taken`: take the screen (Bots wait), or hand it back. */
export const screenLiveApi = {
  take: (machine: number, taken: boolean) =>
    request<{ taken: boolean }>("PUT", `/machines/${machine}/screen/taken`, {
      taken,
    }),
};
