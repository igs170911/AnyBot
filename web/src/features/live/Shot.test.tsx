import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LiveInput } from "../../lib/liveInput";
import { Shot } from "./Shot";

const size = { w: 800, h: 600 };
let sent: LiveInput[] = [];
const take = vi.fn(() => Promise.resolve());

/** The picture is shown at half size, 10 from the left and 20 from the top. */
beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(0);
  sent = [];
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    left: 10,
    top: 20,
    width: 400,
    height: 300,
    right: 410,
    bottom: 320,
    x: 10,
    y: 20,
    toJSON: () => ({}),
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const shown = (taken = true) => {
  render(
    <Shot
      size={size}
      taken={taken}
      driveLabel="drive"
      take={take}
      send={(i) => sent.push(i)}
    >
      <img className="live-shot" alt="pic" src="blob:p" />
    </Shot>,
  );
  return {
    surface: screen.getByRole("button", { name: "drive" }),
    keys: screen.getByRole("textbox", { name: "drive" }),
  };
};

describe("Shot", () => {
  // FR-scr-15
  it("does_not_send_a_pointer_passing_over_and_the_first_press_takes_it_over_before_it_is_sent", async () => {
    vi.useRealTimers();
    const { surface, keys } = shown(false);
    fireEvent.mouseMove(surface as HTMLElement, { clientX: 20, clientY: 30 });
    expect(sent).toEqual([]);
    expect(take).not.toHaveBeenCalled();
    fireEvent.keyDown(keys as HTMLElement, { key: "a" });
    fireEvent.keyDown(keys as HTMLElement, { key: "b" });
    expect(take).toHaveBeenCalledTimes(1);
    expect(sent).toEqual([]);
    await vi.waitFor(() => expect(sent).toHaveLength(2));
    expect(sent.map((s) => (s as { text: string }).text)).toEqual(["a", "b"]);
  });

  // FR-scr-15
  it("tells_a_press_and_a_release_in_the_pictures_pixels_with_the_button_and_the_keys_held", () => {
    const { surface } = shown();
    fireEvent.mouseDown(surface as HTMLElement, {
      clientX: 110,
      clientY: 120,
      button: 2,
      detail: 1,
      ctrlKey: true,
    });
    expect(sent[0]).toEqual({
      type: "down",
      button: "right",
      count: 1,
      mods: ["ctrl"],
      x: 200,
      y: 200,
      w: 800,
      h: 600,
    });
    fireEvent.mouseUp(window, { clientX: 110, clientY: 120, button: 2 });
    expect(sent[1]).toMatchObject({ type: "up", button: "right", x: 200 });
    // a context menu of the browser does not cover the picture
    const menu = fireEvent.contextMenu(surface as HTMLElement);
    expect(menu).toBe(false);
  });

  // FR-scr-15
  it("tells_a_double_click_as_the_second_press_and_ignores_the_middle_button", () => {
    const { surface } = shown();
    fireEvent.mouseDown(surface as HTMLElement, { detail: 2 });
    expect(sent[0]).toMatchObject({ type: "down", count: 2 });
    fireEvent.mouseUp(window);
    sent.length = 0;
    fireEvent.mouseDown(surface as HTMLElement, { button: 1 });
    expect(sent).toEqual([]);
  });

  // FR-scr-15
  it("drags_with_the_button_held_even_outside_the_picture_and_tells_the_release_where_it_is", () => {
    const { surface } = shown();
    fireEvent.mouseDown(surface as HTMLElement, { clientX: 10, clientY: 20 });
    vi.setSystemTime(100);
    fireEvent.mouseMove(window, { clientX: 60, clientY: 70 });
    vi.setSystemTime(200);
    fireEvent.mouseMove(window, { clientX: 5000, clientY: 70 });
    fireEvent.mouseUp(window, { clientX: 5000, clientY: 70 });
    expect(sent.map((s) => s.type)).toEqual(["down", "move", "move", "up"]);
    expect(sent[1]).toMatchObject({ type: "move", buttons: 1, x: 100, y: 100 });
    expect(sent[3]).toMatchObject({ type: "up", x: 9980 });
    // after the release the window is not listened to any more
    sent.length = 0;
    vi.setSystemTime(400);
    fireEvent.mouseMove(window, { clientX: 20, clientY: 20 });
    expect(sent).toEqual([]);
  });

  // FR-scr-15
  it("tells_the_pointer_moving_over_the_picture_but_not_more_than_every_thirty_milliseconds", () => {
    const { surface } = shown();
    const over = (t: number, x: number) => {
      vi.setSystemTime(t);
      fireEvent.mouseMove(surface as HTMLElement, { clientX: x, clientY: 20 });
    };
    over(100, 20);
    over(110, 30);
    over(120, 40);
    over(140, 50);
    expect(sent.map((s) => (s as { x: number }).x)).toEqual([20, 80]);
    expect(sent[0]).toMatchObject({ type: "move", buttons: 0 });
  });

  // FR-scr-15, FR-br-14
  it("tells_the_wheel_once_a_frame_added_up_and_keeps_the_page_from_scrolling", () => {
    const { surface } = shown();
    const notStopped = fireEvent.wheel(surface as HTMLElement, {
      clientX: 110,
      clientY: 120,
      deltaX: 0,
      deltaY: 120,
    });
    expect(notStopped).toBe(false);
    // a mouse that counts in lines
    fireEvent.wheel(surface as HTMLElement, {
      clientX: 110,
      clientY: 120,
      deltaY: 3,
      deltaMode: 1,
    });
    expect(sent).toEqual([]);
    vi.advanceTimersByTime(50);
    expect(sent).toEqual([
      { type: "wheel", x: 200, y: 200, w: 800, h: 600, dx: 0, dy: 240 },
    ]);
  });

  // FR-scr-15
  it("tells_keys_with_the_modifiers_and_leaves_the_paste_shortcut_and_modifier_keys_alone", () => {
    const { keys } = shown();
    const press = (init: KeyboardEventInit) =>
      fireEvent.keyDown(keys as HTMLElement, init);
    expect(press({ key: "a" })).toBe(false);
    press({ key: "c", ctrlKey: true });
    press({ key: "Tab", ctrlKey: true, shiftKey: true });
    press({ key: "ArrowLeft", metaKey: true });
    expect(sent).toEqual([
      { type: "text", text: "a" },
      { type: "key", key: "c", mods: ["ctrl"] },
      { type: "key", key: "Tab", mods: ["ctrl", "shift"] },
      { type: "key", key: "ArrowLeft", mods: ["meta"] },
    ]);
    sent.length = 0;
    press({ key: "Shift", shiftKey: true });
    expect(press({ key: "v", ctrlKey: true })).toBe(true);
    expect(sent).toEqual([]);
  });

  // FR-scr-15
  it("types_what_an_input_method_made_once_when_the_composition_ends", () => {
    const { keys } = shown();
    const box = keys as HTMLTextAreaElement;
    fireEvent.compositionStart(box);
    // the keys the input method eats are not keys
    fireEvent.keyDown(box, { key: "Process" });
    fireEvent.keyDown(box, { key: "n", isComposing: true });
    box.value = "ni";
    fireEvent.input(box, { data: "ni" });
    expect(sent).toEqual([]);
    fireEvent.compositionEnd(box, { data: "你" });
    expect(sent).toEqual([{ type: "text", text: "你" }]);
    expect(box.value).toBe("");
  });

  // the order of Firefox (measured in 162): the input of the finished word comes after compositionend
  it("a_word_is_sent_once_when_the_browser_tells_its_input_after_the_composition_ended", () => {
    const { keys } = shown();
    const box = keys as HTMLTextAreaElement;
    fireEvent.compositionStart(box);
    box.value = "你";
    fireEvent.input(box, { data: "你" });
    fireEvent.compositionEnd(box, { data: "你" });
    fireEvent.input(box, { data: "你" });
    expect(sent).toEqual([{ type: "text", text: "你" }]);
  });

  // FR-scr-15
  it("sends_a_paste_as_text_and_the_text_of_a_keyboard_with_no_key_names", () => {
    const { keys } = shown();
    const box = keys as HTMLTextAreaElement;
    const stopped = fireEvent.paste(box, {
      clipboardData: { getData: () => "貼上的字" },
    });
    expect(stopped).toBe(false);
    box.value = "x";
    fireEvent.input(box, { data: "x" });
    expect(sent).toEqual([
      { type: "text", text: "貼上的字" },
      { type: "text", text: "x" },
    ]);
  });

  // FR-scr-15
  it("focuses_the_hidden_key_box_without_scrolling_on_press", () => {
    const { surface, keys } = shown();
    const focusSpy = vi.spyOn(keys, "focus");
    fireEvent.mouseDown(surface, { clientX: 110, clientY: 120, button: 0 });
    fireEvent.mouseUp(window, { clientX: 110, clientY: 120, button: 0 });
    expect(focusSpy).toHaveBeenCalledWith({ preventScroll: true });
    expect(sent).toEqual([
      {
        type: "down",
        button: "left",
        count: 1,
        mods: [],
        x: 200,
        y: 200,
        w: 800,
        h: 600,
      },
      {
        type: "up",
        button: "left",
        count: 1,
        mods: [],
        x: 200,
        y: 200,
        w: 800,
        h: 600,
      },
    ]);
  });
});
