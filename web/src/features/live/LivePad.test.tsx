import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LiveInput } from "../../lib/liveInput";
import { Shot } from "./Shot";

/** The picture on a touch screen (FR-br-14, FR-scr-15): fingers on it, and the buttons under it. */

const size = { w: 800, h: 600 };
let sent: LiveInput[] = [];
const take = vi.fn(() => Promise.resolve());

/** A touch screen, with the picture shown at half its size from (0, 0). */
beforeEach(() => {
  vi.useFakeTimers();
  sent = [];
  vi.stubGlobal("matchMedia", (q: string) => ({
    matches: /coarse/.test(q),
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    left: 0,
    top: 0,
    width: 400,
    height: 300,
    right: 400,
    bottom: 300,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function shown(more: { whole?: boolean; mac?: boolean } = {}) {
  render(
    <Shot
      size={size}
      taken
      driveLabel="drive"
      take={take}
      send={(i) => sent.push(i)}
      {...more}
    >
      <img className="live-shot" alt="pic" src="blob:p" />
    </Shot>,
  );
  return screen.getByRole("button", { name: "drive" });
}

const finger = (x: number, y: number) => ({ clientX: x, clientY: y });
const tap = (el: HTMLElement, x: number, y: number) => {
  fireEvent.touchStart(el, { touches: [finger(x, y)] });
  // false: the browser is kept from telling the same tap again as a mouse
  expect(fireEvent.touchEnd(el, { touches: [] })).toBe(false);
};
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const what = () =>
  sent.map((i) =>
    i.type === "down" || i.type === "up"
      ? `${i.type} ${i.button} ${i.count} @${i.x},${i.y}`
      : i.type === "key"
        ? [...i.mods, i.key].join("+")
        : i.type,
  );

describe("fingers on the picture", () => {
  it("a_tap_presses_where_it_is_and_opens_no_keyboard", () => {
    tap(shown(), 50, 40);
    expect(what()).toEqual(["down left 1 @100,80", "up left 1 @100,80"]);
    expect(document.activeElement).toBe(document.body);
  });

  it("the_next_touch_does_what_was_chosen_and_then_it_is_a_tap_again", () => {
    const el = shown();
    fireEvent.click(screen.getByRole("radio", { name: "點兩下" }));
    tap(el, 10, 10);
    tap(el, 10, 10);
    expect(what()).toEqual([
      "down left 1 @20,20",
      "up left 1 @20,20",
      "down left 2 @20,20",
      "up left 2 @20,20",
      "down left 1 @20,20",
      "up left 1 @20,20",
    ]);
    sent = [];
    fireEvent.click(screen.getByRole("radio", { name: "右鍵" }));
    tap(el, 10, 10);
    expect(what()[0]).toBe("down right 1 @20,20");
  });

  it("a_finger_that_stays_presses_the_right_button_once", () => {
    const el = shown();
    fireEvent.touchStart(el, { touches: [finger(10, 10)] });
    act(() => vi.advanceTimersByTime(600));
    fireEvent.touchEnd(el, { touches: [] });
    expect(what()).toEqual(["down right 1 @20,20", "up right 1 @20,20"]);
  });

  it("a_finger_that_slides_scrolls_and_does_not_press", () => {
    const el = shown();
    fireEvent.touchStart(el, { touches: [finger(100, 200)] });
    fireEvent.touchMove(el, { touches: [finger(100, 150)] });
    fireEvent.touchEnd(el, { touches: [] });
    expect(sent).toEqual([
      { type: "wheel", x: 200, y: 400, ...size, dx: 0, dy: 100 },
    ]);
  });

  it("a_drag_holds_the_button_from_where_the_finger_came_down", () => {
    const el = shown();
    fireEvent.click(screen.getByRole("radio", { name: "拖曳" }));
    fireEvent.touchStart(el, { touches: [finger(10, 10)] });
    fireEvent.touchMove(el, { touches: [finger(60, 10)] });
    fireEvent.touchEnd(el, { touches: [] });
    expect(what()).toEqual(["down left 1 @20,20", "move", "up left 1 @120,20"]);
    // the next one is a tap again
    sent = [];
    tap(el, 10, 10);
    expect(what()[0]).toBe("down left 1 @20,20");
  });

  it("two_fingers_enlarge_it_and_press_nothing_and_an_enlarged_one_is_moved_not_scrolled", () => {
    const el = shown();
    fireEvent.touchStart(el, { touches: [finger(100, 100), finger(200, 100)] });
    fireEvent.touchMove(el, { touches: [finger(50, 100), finger(250, 100)] });
    fireEvent.touchEnd(el, { touches: [finger(50, 100)] });
    fireEvent.touchEnd(el, { touches: [] });
    expect(screen.getByRole("button", { name: "縮小" })).toBeTruthy();
    fireEvent.touchStart(el, { touches: [finger(100, 200)] });
    // true: the browser moves the picture itself
    expect(fireEvent.touchMove(el, { touches: [finger(100, 150)] })).toBe(true);
    fireEvent.touchEnd(el, { touches: [] });
    expect(sent).toEqual([]);
  });
});

describe("the phone's keyboard", () => {
  const box = () =>
    screen.getByRole("textbox", { name: "drive" }) as HTMLTextAreaElement;
  /** What a phone's keyboard does: the box has what it had and the new character, or one less. */
  const input = (change: (was: string) => string) => {
    box().value = change(box().value);
    fireEvent.input(box());
  };
  const text = (words: string) => ({ type: "text", text: words });

  // INV-live-11
  it("types_there_at_once_and_a_backspace_or_an_enter_without_a_name_is_one", () => {
    shown();
    press("鍵盤");
    expect(document.activeElement).toBe(box());
    input((was) => `${was}王`);
    input((was) => `${was}a`);
    input((was) => was.slice(0, -1));
    input((was) => was.slice(0, -1));
    input((was) => `${was}\n`);
    const key = (k: string) => ({ type: "key", key: k, mods: [] });
    expect(sent).toEqual([
      text("王"),
      text("a"),
      key("Backspace"),
      key("Backspace"),
      key("Enter"),
    ]);
  });

  // INV-live-11
  it("ctrl_is_held_for_the_next_key_only_also_when_the_keyboard_starts_a_word_with_it", () => {
    shown({ whole: true });
    press("鍵盤");
    press("Ctrl");
    expect(
      screen.getByRole("button", { name: "Ctrl" }).getAttribute("aria-pressed"),
    ).toBe("true");
    fireEvent.compositionStart(box());
    fireEvent.compositionUpdate(box(), { data: "s" });
    input((was) => `${was}s`);
    fireEvent.compositionEnd(box(), { data: "s" });
    input((was) => `${was}s`);
    press("Alt");
    press("Tab");
    press("Tab");
    expect(what()).toEqual(["ctrl+s", "text", "alt+Tab", "Tab"]);
  });

  // INV-live-10
  it("words_being_made_go_first_when_the_picture_or_a_key_is_pressed_and_it_stays_open", () => {
    const el = shown();
    press("鍵盤");
    for (const then of [() => tap(el, 50, 40), () => press("Esc")]) {
      sent = [];
      fireEvent.compositionStart(box());
      fireEvent.compositionUpdate(box(), { data: "你好" });
      then();
      fireEvent.compositionEnd(box(), { data: "你好" });
      expect(sent.filter((i) => i.type === "text")).toEqual([text("你好")]);
      expect(sent[0]).toEqual(text("你好"));
      expect(sent.length).toBeGreaterThan(1);
    }
    expect(document.activeElement).toBe(box());
    expect(screen.getByRole("button", { name: "收起" })).toBeTruthy();
  });

  it("closes_with_its_button_and_when_the_phone_puts_it_away", () => {
    const seen = Object.assign(new EventTarget(), { height: 800, scale: 1 });
    vi.stubGlobal("visualViewport", seen);
    const height = (px: number) => {
      seen.height = px;
      act(() => void seen.dispatchEvent(new Event("resize")));
    };
    shown();
    press("鍵盤");
    height(460);
    height(500);
    press("收起");
    expect(screen.getByRole("button", { name: "鍵盤" })).toBeTruthy();
    height(800);
    press("鍵盤");
    height(460);
    height(800);
    expect(screen.getByRole("button", { name: "鍵盤" })).toBeTruthy();
    expect(document.activeElement).toBe(document.body);
  });
});

describe("the buttons under the picture", () => {
  it("hold_a_macs_shortcuts_with_command", () => {
    shown({ whole: true, mac: true });
    for (const name of ["全選", "複製", "貼上", "復原", "換視窗", "Esc"])
      press(name);
    expect(what()).toEqual([
      "meta+a",
      "meta+c",
      "meta+v",
      "meta+z",
      "meta+Tab",
      "Escape",
    ]);
  });

  it("scroll_where_the_person_touched_last", () => {
    const el = shown();
    press("往下捲");
    tap(el, 50, 40);
    press("往上捲");
    expect(sent.filter((i) => i.type === "wheel")).toEqual([
      { type: "wheel", x: 400, y: 300, ...size, dx: 0, dy: 360 },
      { type: "wheel", x: 100, y: 80, ...size, dx: 0, dy: -360 },
    ]);
  });

  it("go_on_while_one_is_held_and_stop_when_it_is_let_go", () => {
    shown();
    const erase = screen.getByRole("button", { name: "刪除" });
    fireEvent.pointerDown(erase);
    act(() => vi.advanceTimersByTime(700));
    fireEvent.pointerUp(erase);
    fireEvent.click(erase);
    const held = sent.length;
    expect(held).toBeGreaterThanOrEqual(2);
    act(() => vi.advanceTimersByTime(1000));
    expect(sent).toHaveLength(held);
    press("刪除");
    expect(sent).toHaveLength(held + 1);
  });
});
