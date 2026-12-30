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

const shown = (taken = true, whole = false) => {
  render(
    <Shot
      size={size}
      taken={taken}
      driveLabel="drive"
      take={take}
      send={(i) => sent.push(i)}
      whole={whole}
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
  it("tells_a_double_click_as_the_second_press_and_a_page_has_no_middle_button", () => {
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
  it("tells_every_move_of_the_pointer_over_the_picture_the_moment_the_browser_does", () => {
    const { surface } = shown();
    const over = (t: number, x: number) => {
      vi.setSystemTime(t);
      fireEvent.mouseMove(surface as HTMLElement, { clientX: x, clientY: 20 });
    };
    over(100, 20);
    over(108, 30);
    over(116, 40);
    expect(sent.map((s) => (s as { x: number }).x)).toEqual([20, 40, 60]);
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

  it("keeps_coalescing_wheel_events_across_frame_rerenders_without_rebinding_the_listener", () => {
    const view = render(
      <Shot
        size={size}
        taken
        driveLabel="drive"
        take={take}
        send={(i) => sent.push(i)}
      >
        <img className="live-shot" alt="pic" src="blob:p1" />
      </Shot>,
    );
    const surface = screen.getByRole("button", { name: "drive" });
    const addSpy = vi.spyOn(surface, "addEventListener");
    fireEvent.wheel(surface, { clientX: 110, clientY: 120, deltaY: 60 });
    // a new live picture arrives before the next animation frame
    view.rerender(
      <Shot
        size={size}
        taken
        driveLabel="drive"
        take={take}
        send={(i) => sent.push(i)}
      >
        <img className="live-shot" alt="pic" src="blob:p2" />
      </Shot>,
    );
    expect(sent).toEqual([]);
    expect(addSpy).not.toHaveBeenCalledWith(
      "wheel",
      expect.any(Function),
      expect.anything(),
    );
    fireEvent.wheel(surface, { clientX: 110, clientY: 120, deltaY: 60 });
    vi.advanceTimersByTime(50);
    expect(sent).toEqual([
      { type: "wheel", x: 200, y: 200, w: 800, h: 600, dx: 0, dy: 120 },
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

const none = { codes: [], mods: [], buttons: 0 };

describe("Shot of a whole screen", () => {
  // INV-live-9
  it("a_key_that_stays_down_is_told_with_its_place_and_named_until_it_comes_up", () => {
    const { keys } = shown(true, true);
    fireEvent.keyDown(keys, { key: "ArrowLeft", code: "ArrowLeft" });
    expect(sent).toEqual([
      { type: "key", key: "ArrowLeft", code: "ArrowLeft", mods: [] },
    ]);
    vi.advanceTimersByTime(200);
    const still = { type: "held", ...none, codes: ["ArrowLeft"] };
    expect(sent.slice(1)).toEqual([still, still]);
    fireEvent.keyUp(keys, { key: "ArrowLeft", code: "ArrowLeft" });
    expect(sent.at(-1)).toEqual({ type: "held", ...none });
    // and then nothing more is told
    sent.length = 0;
    vi.advanceTimersByTime(1000);
    expect(sent).toEqual([]);
  });

  // INV-live-9
  it("what_is_down_is_let_go_when_the_window_loses_the_keyboard_or_the_picture_is_closed", () => {
    for (const gone of [() => fireEvent.blur(window), cleanup]) {
      sent = [];
      const { surface, keys } = shown(true, true);
      fireEvent.mouseDown(surface, { button: 0 });
      fireEvent.keyDown(keys, { key: "Tab", code: "Tab", altKey: true });
      gone();
      expect(sent.at(-1)).toEqual({ type: "held", ...none });
      sent.length = 0;
      vi.advanceTimersByTime(500);
      expect(sent).toEqual([]);
      cleanup();
    }
  });

  // FR-scr-15
  it("alt_stays_down_between_two_tabs_so_the_next_window_can_be_picked", () => {
    const { keys } = shown(true, true);
    const tab = { key: "Tab", code: "Tab", altKey: true };
    fireEvent.keyDown(keys, tab);
    fireEvent.keyUp(keys, tab);
    expect(sent.at(-1)).toEqual({ type: "held", ...none, mods: ["alt"] });
    fireEvent.keyDown(keys, tab);
    fireEvent.keyUp(keys, tab);
    fireEvent.keyUp(keys, { key: "Alt", code: "AltLeft" });
    expect(sent.at(-1)).toEqual({ type: "held", ...none });
  });

  // FR-scr-15
  it("has_a_middle_button_and_one_notch_of_a_mouse_is_one_notch_with_the_keys_held", () => {
    const { surface } = shown(true, true);
    fireEvent.mouseDown(surface, { button: 1 });
    fireEvent.mouseMove(window, { clientX: 20, clientY: 20 });
    fireEvent.mouseUp(window, { button: 1 });
    expect(sent.slice(0, 3)).toMatchObject([
      { type: "down", button: "middle" },
      { type: "move", buttons: 4 },
      { type: "up", button: "middle" },
    ]);
    sent.length = 0;
    fireEvent.wheel(surface, { deltaY: 3, deltaMode: 1, ctrlKey: true });
    fireEvent.wheel(surface, { deltaY: 3, deltaMode: 1, ctrlKey: true });
    // a touchpad turning at the same time is a turn of its own
    fireEvent.wheel(surface, { deltaX: 7, deltaY: 2 });
    vi.advanceTimersByTime(50);
    expect(sent).toMatchObject([
      { type: "wheel", dx: 0, dy: 200, fine: false, mods: ["ctrl"] },
      { type: "wheel", dx: 7, dy: 2, fine: true, mods: [] },
    ]);
  });

  // FR-scr-15
  it("a_key_of_the_picture_is_not_a_key_of_the_page_around_it", () => {
    const page = vi.fn();
    document.addEventListener("keydown", page);
    const { keys } = shown(true, true);
    fireEvent.keyDown(keys, { key: "Escape", code: "Escape" });
    expect(sent[0]).toMatchObject({ type: "key", key: "Escape" });
    expect(page).not.toHaveBeenCalled();
    document.removeEventListener("keydown", page);
  });
});
