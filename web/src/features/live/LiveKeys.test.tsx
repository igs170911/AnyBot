import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { LiveInput } from "../../lib/liveInput";
import { Shot } from "./Shot";

afterEach(cleanup);

function shown(there: boolean) {
  const sent: LiveInput[] = [];
  render(
    <Shot
      size={{ w: 800, h: 600 }}
      taken
      whole
      there={there}
      driveLabel="drive"
      take={() => Promise.resolve()}
      send={(i) => sent.push(i)}
    >
      <img className="live-shot" alt="pic" src="blob:p" />
    </Shot>,
  );
  const keys = screen.getByRole("textbox", { name: "drive" });
  const said = () => sent.filter((i) => i.type !== "held");
  return { keys, said, surface: screen.getByRole("button", { name: "drive" }) };
}

describe("typing on a live screen", () => {
  // INV-live-10
  it("a_press_while_words_are_being_made_sends_the_words_first_and_only_once", () => {
    const { keys, surface, said } = shown(false);
    fireEvent.compositionStart(keys);
    fireEvent.compositionUpdate(keys, { data: "你好" });
    fireEvent.mouseDown(surface, { button: 0 });
    // an input method that tells the end only after the press
    fireEvent.compositionEnd(keys, { data: "你好" });
    expect(said()).toMatchObject([
      { type: "text", text: "你好" },
      { type: "down" },
    ]);
  });

  // INV-live-10
  it("with_the_input_method_of_that_computer_the_one_here_makes_nothing_and_each_key_is_the_key_it_is_on", () => {
    const { keys, said } = shown(true);
    expect((keys as HTMLTextAreaElement).readOnly).toBe(true);
    // a Chinese input method here says Process, or its own sign, for the same key
    fireEvent.keyDown(keys, { key: "Process", code: "KeyJ", keyCode: 229 });
    fireEvent.keyDown(keys, { key: "\u3128", code: "KeyJ" });
    fireEvent.keyDown(keys, { key: "3", code: "Digit3" });
    fireEvent.keyDown(keys, { key: "Process", code: "Slash", shiftKey: true });
    const key = (k: string) => ({ type: "key", key: k, mods: [], there: true });
    expect(said()).toMatchObject([key("j"), key("j"), key("3"), key("?")]);
  });

  // INV-live-10
  it("shift_by_itself_is_pressed_there_and_shift_with_a_letter_is_only_the_letter", () => {
    const { keys, said } = shown(true);
    fireEvent.keyDown(keys, { key: "Shift", code: "ShiftLeft" });
    fireEvent.keyUp(keys, { key: "Shift", code: "ShiftLeft" });
    expect(said()).toMatchObject([{ type: "key", key: "Shift", there: true }]);
    fireEvent.keyDown(keys, { key: "Shift", code: "ShiftLeft" });
    fireEvent.keyDown(keys, { key: "A", code: "KeyA", shiftKey: true });
    fireEvent.keyUp(keys, { key: "Shift", code: "ShiftLeft" });
    expect(said().slice(1)).toMatchObject([{ key: "A", mods: [] }]);
  });

  it("with_the_input_method_here_shift_by_itself_stays_here", () => {
    const { keys, said } = shown(false);
    fireEvent.keyDown(keys, { key: "Shift", code: "ShiftLeft" });
    fireEvent.keyUp(keys, { key: "Shift", code: "ShiftLeft" });
    expect(said()).toEqual([]);
  });
});
