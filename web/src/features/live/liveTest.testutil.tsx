import { act, fireEvent, screen } from "@testing-library/react";
import { type Mock, vi } from "vitest";
import { t } from "../../i18n";
import type { LiveState } from "../../lib/browserLive";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { FakeRtc } from "../../lib/screenVideo/fakeRtc.testutil";

export { FakeRtc };

import type { LiveFrame } from "../../lib/liveSocket";
import type { ScreenState } from "../../lib/screenLive";
import type { ThreadLive } from "../../lib/threadLive";

/** What the tests of the Bot's picture share: the sockets the panes opened, the server's answers, and the events. */
export type On = {
  state: (s: never) => void;
  frame: (f: LiveFrame) => void;
};
/** The live sockets the panes opened, newest last. */
export const socks: { path: string; on: On; send: Mock; close: Mock }[] = [];
/** The `liveSocket` module with `openLiveSocket` that opens nothing and remembers it in `socks`. */
export const socketMock = (orig: object) => ({
  ...orig,
  openLiveSocket: (path: string, on: On) => {
    const s = { path, on, send: vi.fn(), close: vi.fn() };
    socks.push(s);
    return { send: s.send, close: s.close };
  },
});
export const lastSock = () => socks[socks.length - 1] as (typeof socks)[number];
export const BROWSER = "/api/threads/5/browser/live";
/** The drawer of conversation 5 asks for the screen as that conversation sees it (its own desktop, when it has one). */
export const SCREEN = "/api/machines/1/screen/live?thread=5";
export const count = (path: string) =>
  socks.filter((s) => s.path === path).length;
export const opens = (path: string) => count(path) > 0;
/** What a pane's socket is told: the state of the browser tab or of the screen. */
export const tell = (s: LiveState | ScreenState) =>
  lastSock().on.state(s as never);
export const show = (w: number, h: number, sw = w, sh = h): LiveFrame => ({
  url: "blob:pic",
  w,
  h,
  sw,
  sh,
});

/** The video the screen's pane plays has a picture of this size now. */
export const showVideo = (w: number, h: number) => {
  const v = document.querySelector("video") as HTMLVideoElement;
  Object.defineProperty(v, "videoWidth", { value: w, configurable: true });
  Object.defineProperty(v, "videoHeight", { value: h, configurable: true });
  act(() => {
    v.dispatchEvent(new Event("loadedmetadata"));
  });
};

/** The server's events (the pages tap them): `push` gives one of thread 5. */
export const taps = new Set<(e: unknown) => void>();
export const eventMock = () => ({
  onServerEvent: (fn: (e: unknown) => void) => {
    taps.add(fn);
    return () => taps.delete(fn);
  },
});
export const push = (kind: string, body: object) => {
  for (const tap of [...taps]) tap({ seq: 1, kind, body, thread_id: 5 });
};

export const HOST = { id: 1, name: "studio", is_host: true };
/** The server says what the Bot's pictures of thread 5 are. */
export const view = { machine: HOST, taken: false };
/** The list the server gives: the browser and the host's screen, each looked at or greyed. */
export const sourcesOf = (
  browser: boolean,
  screenOk = true,
): ThreadLive["sources"] => [
  browser
    ? { id: "browser", kind: "browser", ok: true }
    : { id: "browser", kind: "browser", ok: false, reason: "no_browser" },
  screenOk
    ? { id: "screen:1", kind: "screen", machine: HOST, ok: true }
    : {
        id: "screen:1",
        kind: "screen",
        machine: HOST,
        ok: false,
        reason: "no_screen",
      },
];
export const bots = (current: ThreadLive["current"], both = false) => {
  const browser = current === "browser" || both;
  const scr = current === "screen" || both;
  return fakeApi({
    "POST /machines/:id/screen/stream": { sdp: "answer-sdp" },
    "GET /threads/:id/live": {
      current,
      browser: browser ? view : null,
      screen: scr ? view : null,
      sources:
        current === "none" ? sourcesOf(false, false) : sourcesOf(browser, true),
    },
  });
};
/** Open the list in the title bar and pick the line with these words. */
export const pickSource = async (name: string) => {
  fireEvent.click(
    await screen.findByRole("button", { name: t("threads.live.segLabel") }),
  );
  fireEvent.click(
    await screen.findByRole("option", { name: new RegExp(name) }),
  );
};
