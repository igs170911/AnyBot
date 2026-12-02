import {
  act,
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { usePopover } from "./usePopover";

configure({ asyncUtilTimeout: 5000 });

afterEach(cleanup);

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

  it("closes when the area holding its button scrolls", () => {
    render(<Probe />);
    fireEvent.click(screen.getByText("open"));
    act(() => {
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
