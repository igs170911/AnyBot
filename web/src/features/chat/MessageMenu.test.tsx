import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { Copy, Trash2 } from "lucide-react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { stubBrowser } from "../../ui/browser.testutil";
import { MessageMenu, useLongPress } from "./MessageMenu";

const copy = vi.fn();
const remove = vi.fn();

function Message() {
  const [open, setOpen] = useState(false);
  const press = useLongPress(() => setOpen(true));
  return (
    <>
      <p data-testid="row" {...press}>
        你好
      </p>
      <MessageMenu
        open={open}
        setOpen={setOpen}
        info="husky · 3 秒"
        items={[
          { key: "copy", label: "複製", icon: Copy, run: copy },
          {
            key: "del",
            label: "刪除",
            icon: Trash2,
            run: remove,
            group: "turn",
          },
        ]}
      />
      <input aria-label="elsewhere" />
    </>
  );
}

const row = () => screen.getByTestId("row");
const isOpen = () => screen.queryByRole("menu") !== null;
const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));
/** jsdom has no PointerEvent: a mouse event with the pointer's kind on it. */
function finger(
  type: string,
  at: { x: number; y: number } = { x: 50, y: 50 },
  pointerType = "touch",
  on: Element = row(),
) {
  const e = new MouseEvent(type, {
    bubbles: true,
    clientX: at.x,
    clientY: at.y,
  });
  Object.defineProperty(e, "pointerType", { value: pointerType });
  act(() => {
    on.dispatchEvent(e);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  stubBrowser();
  render(<Message />);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  copy.mockClear();
  remove.mockClear();
});

describe("holding a finger on a message", () => {
  it("opens its menu after half a second, also when the finger shakes a little", () => {
    finger("pointerdown");
    finger("pointermove", { x: 54, y: 56 });
    wait(499);
    expect(isOpen()).toBe(false);
    wait(1);
    expect(isOpen()).toBe(true);
    finger("pointerup");
    expect(isOpen()).toBe(true);
  });

  it.each([
    ["it is let go early", () => finger("pointerup")],
    ["the page is scrolled", () => finger("pointermove", { x: 50, y: 65 })],
    ["the browser takes the touch over", () => finger("pointercancel")],
    [
      "words are being selected",
      () => fireEvent(document, new Event("selectionchange")),
    ],
  ])("does not open it when %s", (_, happens) => {
    finger("pointerdown");
    wait(200);
    happens();
    wait(1000);
    expect(isOpen()).toBe(false);
  });

  it("does not open it over words that are selected already", () => {
    vi.spyOn(window, "getSelection").mockReturnValue({
      toString: () => "你好",
    } as Selection);
    finger("pointerdown");
    wait(1000);
    expect(isOpen()).toBe(false);
  });

  it("does not open it for a mouse button held down", () => {
    finger("pointerdown", { x: 50, y: 50 }, "mouse");
    wait(1000);
    expect(isOpen()).toBe(false);
  });
});

describe("the menu of a message", () => {
  const dots = () =>
    screen.getByRole("button", { name: t("chat.msg.moreOptions") });

  it("does what was picked once, and closes", () => {
    fireEvent.click(dots());
    expect(screen.getByText("husky · 3 秒")).toBeTruthy();
    expect(screen.getAllByRole("separator")).toHaveLength(2);
    fireEvent.click(screen.getByRole("menuitem", { name: "複製" }));
    expect(copy).toHaveBeenCalledTimes(1);
    expect(remove).not.toHaveBeenCalled();
    expect(isOpen()).toBe(false);
  });

  it("closes when something else is pressed, not when the menu itself is", () => {
    fireEvent.click(dots());
    finger("pointerdown", undefined, "touch", screen.getByRole("menu"));
    expect(isOpen()).toBe(true);
    finger("pointerdown", undefined, "touch", document.body);
    expect(isOpen()).toBe(false);
  });

  it("closes when the keyboard leaves it, and stays while it moves into the menu", () => {
    fireEvent.click(dots());
    fireEvent.blur(dots(), {
      relatedTarget: screen.getAllByRole("menuitem")[0],
    });
    wait(1000);
    expect(isOpen()).toBe(true);
    fireEvent.blur(dots(), {
      relatedTarget: screen.getByLabelText("elsewhere"),
    });
    wait(150);
    expect(isOpen()).toBe(false);
  });
});
