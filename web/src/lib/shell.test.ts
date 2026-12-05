import { afterEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "./api";

const taps: ((e: ServerEvent) => void)[] = [];
vi.mock("./eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    taps.push(fn);
    return () => taps.splice(taps.indexOf(fn), 1);
  },
}));

const { FRESH_MS, inShell, noteFor, noticeBody, startShellNotices } =
  await import("./shell");

const notice = (body: Record<string, unknown>, at_ms = Date.now()) =>
  ({
    seq: 1,
    at_ms,
    kind: "push.notice",
    actor: "system",
    body,
    client_id: null,
    thread_id: null,
    turn_id: null,
    bot_id: null,
  }) as ServerEvent;

function withBridge() {
  const notify = vi.fn(() => Promise.resolve());
  (window as { anybotShell?: unknown }).anybotShell = { notify };
  return notify;
}

afterEach(() => {
  delete (window as { anybotShell?: unknown }).anybotShell;
  location.hash = "";
  vi.restoreAllMocks();
});

describe("desktop shell notices (#250)", () => {
  it("knows when the page runs inside the shell", () => {
    expect(inShell()).toBe(false);
    (window as { anybotShell?: unknown }).anybotShell = { notify: 1 };
    expect(inShell()).toBe(false);
    withBridge();
    expect(inShell()).toBe(true);
  });

  it("writes the body in the page's language", () => {
    expect(noticeBody("")).toBe("做好了");
    expect(noticeBody("plain")).toBe("plain");
    expect(
      noticeBody(
        '@i18n:{"code":"push_flow_waiting","params":{"prompt":"發嗎"}}',
      ),
    ).toBe("等你確認：發嗎");
  });

  it("turns a fresh push.notice into a note and skips old ones and other kinds", () => {
    const e = notice({
      title: "小研",
      body: "",
      tag: "bot-3",
      url: "#/chat/3/8",
    });
    expect(noteFor(e, Date.now())).toEqual({
      title: "小研",
      body: "做好了",
      tag: "bot-3",
      url: "#/chat/3/8",
    });
    expect(noteFor(e, e.at_ms + FRESH_MS + 1)).toBeNull();
    expect(noteFor({ ...e, kind: "turn.ended" }, Date.now())).toBeNull();
    expect(noteFor(notice({}), Date.now())).toEqual({
      title: "AnyBot",
      body: "做好了",
      url: "",
      tag: "",
    });
  });

  it("does not show the conversation the person is looking at", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    location.hash = "#/chat/3/8";
    const e = notice({ title: "小研", body: "x", url: "#/chat/3/8" });
    expect(noteFor(e, Date.now())).toBeNull();
    location.hash = "#/chat/3/9";
    expect(noteFor(e, Date.now())?.body).toBe("x");
  });

  it("sends notes through the bridge only inside the shell", () => {
    const stopOutside = startShellNotices();
    expect(taps).toHaveLength(0);
    stopOutside();
    const notify = withBridge();
    const stop = startShellNotices();
    taps[0]?.(notice({ title: "小研", body: "要繼續嗎？", url: "#/chat/1/2" }));
    expect(notify).toHaveBeenCalledWith({
      title: "小研",
      body: "要繼續嗎？",
      url: "#/chat/1/2",
      tag: "",
    });
    stop();
    expect(taps).toHaveLength(0);
  });
});
