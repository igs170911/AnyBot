import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { SETTLE_MS, usePopover } from "./usePopover";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

// jsdom has no ResizeObserver; the menu placement only needs it to exist
beforeAll(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

function Probe() {
  const pop = usePopover<HTMLDivElement>();
  return (
    <>
      <div data-testid="rail">
        <div ref={pop.ref}>
          <button type="button" onClick={() => pop.setOpen(true)}>
            open
          </button>
        </div>
        {pop.open ? (
          <div ref={pop.popRef} data-testid="menu">
            menu
          </div>
        ) : null}
      </div>
      <div data-testid="chat">chat</div>
    </>
  );
}

const menu = () => screen.queryByTestId("menu");

describe("usePopover", () => {
  it("stays open when another area scrolls (the chat following a reply)", () => {
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    act(() => {
      fireEvent.scroll(screen.getByTestId("chat"));
    });
    expect(menu()).not.toBeNull();
  });

  it("stays open when the menu scrolls inside itself", () => {
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    act(() => {
      fireEvent.scroll(screen.getByTestId("menu"));
    });
    expect(menu()).not.toBeNull();
  });

  it("ignores a scroll that lands right after opening", () => {
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    act(() => {
      fireEvent.scroll(screen.getByTestId("rail"));
    });
    expect(menu()).not.toBeNull();
  });

  it("stays open when the list under it moves by itself (a Bot goes to the top)", () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    vi.advanceTimersByTime(SETTLE_MS + 1);
    act(() => {
      fireEvent.scroll(screen.getByTestId("rail"));
    });
    expect(menu()).not.toBeNull();
  });

  it("closes when the person scrolls the area holding its button", () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    vi.advanceTimersByTime(SETTLE_MS + 1);
    act(() => {
      fireEvent.wheel(screen.getByTestId("rail"));
      fireEvent.scroll(screen.getByTestId("rail"));
    });
    expect(menu()).toBeNull();
  });

  it("closes on Escape", () => {
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    act(() => {
      fireEvent.keyDown(document, { key: "Escape" });
    });
    expect(menu()).toBeNull();
  });
});
