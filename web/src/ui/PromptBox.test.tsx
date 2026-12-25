import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { PromptBox } from "./PromptBox";

afterEach(cleanup);

function Sample({ onSend, busy }: { onSend: () => void; busy?: boolean }) {
  const [v, setV] = useState("");
  return (
    <PromptBox
      label="要做什麼？"
      send="送出"
      value={v}
      onChange={setV}
      onSend={onSend}
      busy={busy}
    >
      <span>給研究助理</span>
    </PromptBox>
  );
}

const box = () => screen.getByRole("textbox", { name: "要做什麼？" });
const button = () => screen.getByRole("button", { name: "送出" });

test("Enter or the button sends; Shift+Enter and Enter of an input method do not", () => {
  const onSend = vi.fn();
  render(<Sample onSend={onSend} />);
  expect(screen.getByText("給研究助理")).toBeTruthy();
  fireEvent.change(box(), { target: { value: "比較三款筆電" } });
  fireEvent.keyDown(box(), { key: "Enter", shiftKey: true });
  fireEvent.keyDown(box(), { key: "Enter", isComposing: true });
  expect(onSend).not.toHaveBeenCalled();
  fireEvent.keyDown(box(), { key: "Enter" });
  fireEvent.click(button());
  expect(onSend).toHaveBeenCalledTimes(2);
});

test("nothing is sent while there is nothing to say, or while the last one is on its way", () => {
  const onSend = vi.fn();
  const { rerender } = render(<Sample onSend={onSend} busy />);
  fireEvent.change(box(), { target: { value: "做報告" } });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(button().hasAttribute("disabled")).toBe(true);
  rerender(<Sample onSend={onSend} />);
  fireEvent.change(box(), { target: { value: "   " } });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(button().hasAttribute("disabled")).toBe(true);
  expect(onSend).not.toHaveBeenCalled();
});

test("more than fits in a line of a phone takes the whole width", () => {
  render(<Sample onSend={() => {}} />);
  const form = () => screen.getByRole("form").className;
  expect(form()).toBe("ui-prompt");
  fireEvent.change(box(), { target: { value: "幫我比較三款除濕機，用表格" } });
  expect(form()).toContain("tall");
  fireEvent.change(box(), { target: { value: "" } });
  expect(form()).toBe("ui-prompt");
});
