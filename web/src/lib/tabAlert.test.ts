import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "./api";

const taps = new Set<(e: ServerEvent) => void>();
const chime = vi.hoisted(() => ({ play: vi.fn(() => true) }));

vi.mock("./eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    taps.add(fn);
    return () => taps.delete(fn);
  },
}));
vi.mock("./chime", () => ({
  playChime: chime.play,
  primeOnFirstGesture: () => () => {},
}));

const ev = (kind: string, body: unknown = {}): ServerEvent =>
  ({ seq: 1, kind, body }) as unknown as ServerEvent;
const emit = (e: ServerEvent) => {
  for (const f of taps) f(e);
};
function visibility(state: "visible" | "hidden") {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => state,
  });
}

let stop = () => {};
beforeEach(async () => {
  vi.resetModules();
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-12-02T10:00:00Z"));
  chime.play.mockClear();
  localStorage.clear();
  visibility("visible");
  const mod = await import("./tabAlert");
  stop = mod.startTabAlert();
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe("the title of a tab", () => {
  it("a_chat_names_the_tab_and_leaving_puts_the_page_title_back", async () => {
    const mod = await import("./tabAlert");
    document.title = "AnyBot";
    stop();
    stop = mod.startTabAlert();
    mod.setBaseTitle("計畫 · 小研");
    expect(document.title).toBe("計畫 · 小研");
    visibility("hidden");
    emit(ev("turn.ended", { reason: "done" }));
    expect(document.title).toBe("(1) 計畫 · 小研");
    mod.setBaseTitle(null);
    expect(document.title).toBe("(1) AnyBot");
  });
});

describe("the chime of a tab", () => {
  it("sounds_for_a_finished_task_in_front_and_in_the_background", () => {
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1500);
    visibility("hidden");
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).toHaveBeenCalledTimes(2);
    expect(document.title).toMatch(/^\(1\)/);
  });

  it("sounds_for_an_approval_card_but_not_for_streamed_text", () => {
    for (const k of ["text.delta", "text.done", "tool.call", "turn.started"])
      emit(ev(k, { reason: "done" }));
    expect(chime.play).not.toHaveBeenCalled();
    emit(ev("gate.asked", { shown: "ls" }));
    expect(chime.play).toHaveBeenCalledTimes(1);
  });

  // FR-set-16
  it("several_within_a_second_make_one_chime", () => {
    emit(ev("turn.ended", { reason: "done" }));
    emit(ev("gate.asked", {}));
    vi.advanceTimersByTime(400);
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(700);
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).toHaveBeenCalledTimes(2);
  });

  it("the_tab_switch_turns_it_off", async () => {
    const { setTabAlert } = await import("./tabAlert");
    setTabAlert(false);
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).not.toHaveBeenCalled();
    setTabAlert(true);
    emit(ev("turn.ended", { reason: "done" }));
    expect(chime.play).toHaveBeenCalledTimes(1);
  });
});
