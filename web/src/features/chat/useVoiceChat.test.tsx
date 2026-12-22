import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ServerEvent } from "../../lib/api";
import * as eventStream from "../../lib/eventStream";
import { Button } from "../../ui/Button";
import { useVoiceChat } from "./useVoiceChat";
import { VoiceBar } from "./VoiceBar";

const THREAD = 42;

/** The browser's voice: reads one sentence at a time, until `finish()` or cancel. */
class Voice {
  said: string[] = [];
  private now: { onend: (() => void) | null } | null = null;
  speak = (u: { text: string; onend: (() => void) | null }) => {
    this.said.push(u.text);
    this.now = u;
  };
  cancel = () => {
    this.now = null;
  };
  get silent() {
    return this.now === null;
  }
  finish() {
    const u = this.now;
    this.now = null;
    act(() => u?.onend?.());
  }
}

/** The browser's microphone: the recogniser the page is listening with, if any. */
class Mic {
  static open: Mic | null = null;
  static starts = 0;
  onresult: ((e: unknown) => void) | null = null;
  onerror: ((e: { error: string }) => void) | null = null;
  onend: (() => void) | null = null;
  start() {
    Mic.open = this;
    Mic.starts += 1;
  }
  stop() {
    this.abort();
  }
  abort() {
    if (Mic.open === this) Mic.open = null;
  }
}

function hear(text: string, isFinal = true) {
  act(() =>
    Mic.open?.onresult?.({
      resultIndex: 0,
      results: [Object.assign([{ transcript: text }], { isFinal })],
    }),
  );
}

let voice: Voice;
let taps: Set<(e: ServerEvent) => void>;

function event(kind: string, body: object = {}, thread_id = THREAD) {
  const e = { seq: 1, at_ms: 1, actor: "bot", client_id: null };
  act(() => {
    for (const tap of [...taps])
      tap({ ...e, kind, body, thread_id, turn_id: 1, bot_id: 1 });
  });
}
const says = (text: string) => event("text.delta", { text });

type Sent = [string, "queue" | "now"];

function Chat(p: {
  running: boolean;
  thread: number | null;
  sent: Sent[];
  onStop: () => void;
}) {
  const v = useVoiceChat({
    threadId: p.thread,
    running: p.running,
    onSend: (text, mode) => p.sent.push([text, mode]),
    onStop: p.onStop,
  });
  return (
    <>
      <Button onClick={v.toggle}>voice</Button>
      <textarea aria-label="draft" />
      <VoiceBar voice={v} />
    </>
  );
}

/** A chat with the live voice switched on. */
function talk() {
  const sent: Sent[] = [];
  const onStop = vi.fn();
  const page = (running: boolean, thread: number | null = THREAD) => (
    <Chat running={running} thread={thread} sent={sent} onStop={onStop} />
  );
  const r = render(page(false));
  fireEvent.click(screen.getByText("voice"));
  return {
    sent,
    onStop,
    working: (on: boolean) => r.rerender(page(on)),
    goTo: (thread: number | null) => r.rerender(page(false, thread)),
    leave: r.unmount,
  };
}

const press = (key: Parameters<typeof t>[0]) =>
  fireEvent.click(screen.getByRole("button", { name: t(key) }));
const shows = (key: Parameters<typeof t>[0]) =>
  screen.queryByText(t(key)) !== null;
const space = (at: Element = document.body) =>
  fireEvent.keyDown(at, { code: "Space", key: " " });

beforeEach(() => {
  vi.useFakeTimers();
  voice = new Voice();
  taps = new Set();
  Mic.open = null;
  Mic.starts = 0;
  vi.stubGlobal(
    "SpeechSynthesisUtterance",
    class {
      onend = null;
      constructor(public text: string) {}
    },
  );
  vi.stubGlobal("speechSynthesis", voice);
  vi.stubGlobal("SpeechRecognition", Mic);
  vi.stubGlobal("isSecureContext", true);
  vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
    taps.add(fn);
    return () => taps.delete(fn);
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("reading the answer aloud", () => {
  it("reads an answer that comes whole, sentence by sentence", () => {
    talk();
    event("text.done", { final: "今天晴天。氣溫很舒服！記得喝水" });
    expect(voice.said).toEqual(["今天晴天。"]);
    voice.finish();
    voice.finish();
    expect(voice.said).toEqual(["今天晴天。", "氣溫很舒服！", "記得喝水"]);
  });

  it("does not read an answer again when it is finished after it streamed", () => {
    talk();
    says("今天晴天。氣溫");
    says("很舒服");
    event("text.done", { final: "今天晴天。氣溫很舒服" });
    event("turn.ended", { reason: "done" });
    for (let i = 0; i < 4; i += 1) voice.finish();
    expect(voice.said).toEqual(["今天晴天。", "氣溫很舒服"]);
  });

  it("leaves out the half sentence of an answer that was cut off", () => {
    talk();
    says("今天晴天。然後我們要先把");
    voice.finish();
    event("text.done", {
      interrupted: true,
      final: "今天晴天。然後我們要先把",
    });
    event("turn.ended", { reason: "stopped" });
    expect(voice.said).toEqual(["今天晴天。"]);
    expect(voice.silent).toBe(true);
    // the next answer starts clean
    event("text.done", { final: "好的。" });
    expect(voice.said).toEqual(["今天晴天。", "好的。"]);
  });

  it("does not read what is said in another conversation", () => {
    talk();
    event("text.done", { final: "別的對話。" }, THREAD + 1);
    expect(voice.said).toEqual([]);
  });

  it("is quiet at once when muted, and reads again when unmuted", () => {
    talk();
    says("第一句。第二句。");
    press("chat.voice.mute");
    expect(voice.silent).toBe(true);
    says("第三句。");
    expect(voice.said).toEqual(["第一句。"]);
    press("chat.voice.unmute");
    says("第四句。");
    expect(voice.said).toEqual(["第一句。", "第四句。"]);
  });

  it.each([
    ["the voice is closed", () => press("chat.voice.close")],
    [
      "the switch beside send is pressed",
      () => fireEvent.click(screen.getByText("voice")),
    ],
  ])("stops reading and listening when %s", (_, close) => {
    talk();
    says("第一句。第二句。");
    close();
    expect(voice.silent).toBe(true);
    expect(Mic.open).toBeNull();
    says("第三句。");
    expect(voice.said).toEqual(["第一句。"]);
    expect(shows("chat.voice.listening")).toBe(false);
  });

  it("stops reading and listening when the conversation is left", () => {
    const chat = talk();
    expect(Mic.open).not.toBeNull();
    says("第一句。第二句。");
    chat.goTo(null);
    expect(voice.silent).toBe(true);
    chat.goTo(THREAD);
    chat.leave();
    expect(voice.silent).toBe(true);
    expect(Mic.open).toBeNull();
    expect(taps.size).toBe(0);
  });
});

describe("cutting in", () => {
  it("stops the voice and the Bot with Space", () => {
    const chat = talk();
    chat.working(true);
    says("第一句。第二句。");
    expect(space()).toBe(false); // the page does not scroll
    expect(voice.silent).toBe(true);
    expect(chat.onStop).toHaveBeenCalledTimes(1);
  });

  it("only stops the voice when the Bot has already finished", () => {
    const chat = talk();
    says("第一句。第二句。");
    space();
    expect(voice.silent).toBe(true);
    expect(chat.onStop).not.toHaveBeenCalled();
    expect(shows("chat.voice.listening")).toBe(true);
  });

  it("leaves Space alone while typing, with a shortcut, and when nothing is being said", () => {
    const chat = talk();
    expect(space()).toBe(true);
    chat.working(true);
    says("第一句。");
    screen.getByLabelText("draft").focus();
    expect(space(screen.getByLabelText("draft"))).toBe(true);
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(document.body, { code: "Space", ctrlKey: true });
    fireEvent.keyDown(document.body, { code: "KeyA" });
    expect(voice.silent).toBe(false);
    expect(chat.onStop).not.toHaveBeenCalled();
  });

  it("with headphones, sends what is said over the answer right away", () => {
    const chat = talk();
    fireEvent.click(
      screen.getByRole("switch", { name: t("chat.voice.bargeIn") }),
    );
    chat.working(true);
    says("第一句。第二句。");
    hear("等等", false);
    expect(voice.silent).toBe(true);
    hear("等等，先看台中");
    act(() => vi.advanceTimersByTime(1200));
    expect(chat.sent).toEqual([["等等，先看台中", "now"]]);
  });
});

describe("listening", () => {
  it("closes the microphone while the Bot works or speaks, and opens it after", () => {
    const chat = talk();
    expect(Mic.open).not.toBeNull();
    chat.working(true);
    expect(Mic.open).toBeNull();
    says("第一句。");
    chat.working(false);
    expect(Mic.open).toBeNull(); // it would hear the Bot
    voice.finish();
    expect(Mic.open).not.toBeNull();
    expect(shows("chat.voice.listening")).toBe(true);
  });

  it("sends what was said without waiting for the pause", () => {
    const chat = talk();
    hear("幫我查天氣", false);
    press("chat.voice.sendNow");
    expect(chat.sent).toEqual([["幫我查天氣", "queue"]]);
    act(() => vi.advanceTimersByTime(5000));
    expect(chat.sent).toHaveLength(1);
  });

  it("keeps listening when the browser ends the recognition by itself", () => {
    talk();
    const { open } = Mic;
    act(() => open?.onend?.());
    expect(Mic.starts).toBe(2);
    act(() => open?.onerror?.({ error: "no-speech" }));
    expect(shows("chat.voice.listening")).toBe(true);
    expect(shows("chat.voice.micDenied")).toBe(false);
  });

  it("drops what was half said when the microphone is paused", () => {
    const chat = talk();
    hear("先不要送", false);
    press("chat.voice.pauseMic");
    act(() => vi.advanceTimersByTime(5000));
    expect(chat.sent).toEqual([]);
    expect(Mic.open).toBeNull();
    expect(shows("chat.voice.paused")).toBe(true);
    press("chat.voice.resumeMic");
    expect(Mic.open).not.toBeNull();
  });

  it("says the microphone is not allowed, and tries again when asked", () => {
    talk();
    act(() => Mic.open?.onerror?.({ error: "not-allowed" }));
    expect(shows("chat.voice.micDenied")).toBe(true);
    expect(shows("chat.voice.paused")).toBe(true);
    expect(shows("chat.voice.listening")).toBe(false);
    // answers are still read
    says("第一句。");
    expect(voice.said).toEqual(["第一句。"]);
    voice.finish();
    const before = Mic.starts;
    press("chat.voice.resumeMic");
    expect(Mic.starts).toBe(before + 1);
    expect(shows("chat.voice.micDenied")).toBe(false);
    expect(shows("chat.voice.listening")).toBe(true);
  });
});

describe("a browser that cannot do it all", () => {
  it("says it cannot listen, and still reads the answers", () => {
    vi.stubGlobal("SpeechRecognition", undefined);
    talk();
    expect(shows("chat.voice.unsupported")).toBe(true);
    expect(shows("chat.voice.listening")).toBe(false);
    says("第一句。");
    expect(voice.said).toEqual(["第一句。"]);
  });

  it("says it cannot read aloud, and still listens", () => {
    vi.stubGlobal("SpeechSynthesisUtterance", undefined);
    const chat = talk();
    expect(shows("chat.voice.noTts")).toBe(true);
    says("第一句。");
    hear("你好");
    act(() => vi.advanceTimersByTime(1200));
    expect(chat.sent).toEqual([["你好", "queue"]]);
  });
});
