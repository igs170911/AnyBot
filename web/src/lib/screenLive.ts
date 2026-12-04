import { openLiveStream } from "./liveStream";
import { request } from "./request";

/** What the live view of a machine's screen says about it (`state` event). */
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
  /** The person is driving it. */
  taken?: boolean;
};

/** One picture: a PNG (base64) of `w`×`h`, of a screen of `sw`×`sh` pixels. */
export type ScreenFrame = {
  data: string;
  mime: string;
  w: number;
  h: number;
  sw: number;
  sh: number;
};

/**
 * Open the live view of a machine's screen. The server looks at the screen only while this is open;
 * closing it stops that. Returns the function that closes it.
 */
export function watchScreen(
  machine: number,
  on: {
    state: (s: ScreenState) => void;
    frame: (f: ScreenFrame) => void;
  },
): () => void {
  return openLiveStream(`/api/machines/${machine}/screen/live`, on);
}

/** What the person does in the picture; a point is in the picture's pixels (`w`×`h`). */
export type ScreenInput =
  | { type: "click"; x: number; y: number; w: number; h: number }
  | {
      type: "wheel";
      x: number;
      y: number;
      w: number;
      h: number;
      dx: number;
      dy: number;
    }
  | { type: "key"; key: string }
  | { type: "text"; text: string };

/** The machine whose screen a conversation has now, and whether the person drives it. */
export type ThreadScreen = {
  machine: { id: number; name: string; is_host: boolean } | null;
  taken?: boolean;
};

/** `/api/machines/{id}/screen/…`: take the screen, hand it back, send the person's input. */
export const screenLiveApi = {
  take: (machine: number, taken: boolean) =>
    request<{ taken: boolean }>("PUT", `/machines/${machine}/screen/taken`, {
      taken,
    }),
  send: (machine: number, input: ScreenInput) =>
    request<{ ok: boolean }>(
      "POST",
      `/machines/${machine}/screen/input`,
      input,
    ),
  ofThread: (thread: number) =>
    request<ThreadScreen>("GET", `/threads/${thread}/screen`),
};
