//! Property tests for the fixed menu-closing-on-scroll bugs (#689).
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import fc from "fast-check";
import { afterEach, beforeAll, describe, it, vi } from "vitest";
import { SETTLE_MS, usePopover } from "./usePopover";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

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

const where = fc.constantFrom("chat", "menu", "rail", "document");
const steps = fc.array(
  fc.record({
    at: where,
    wait: fc.integer({ min: 0, max: 400 }),
    byHand: fc.boolean(),
  }),
  { minLength: 1, maxLength: 6 },
);

describe("usePopover properties", () => {
  // bug: 9cbdc20f, 6da1de3e
  it("only a scroll by hand that moves the button's area, after the first moments, closes the menu", () => {
    fc.assert(
      fc.property(steps, (list) => {
        vi.useFakeTimers({ toFake: ["performance"] });
        render(<Probe />);
        fireEvent.click(screen.getByText("open"));
        let elapsed = 0;
        let shouldClose = false;
        let touched = false;
        for (const s of list) {
          vi.advanceTimersByTime(s.wait);
          elapsed += s.wait;
          const target =
            s.at === "document"
              ? document
              : (screen.queryByTestId(s.at) ?? document.body);
          if (shouldClose) break;
          touched ||= s.byHand;
          act(() => {
            if (s.byHand) fireEvent.wheel(target);
            fireEvent.scroll(target);
          });
          if (
            touched &&
            (s.at === "rail" || s.at === "document") &&
            elapsed >= SETTLE_MS
          )
            shouldClose = true;
        }
        const open = screen.queryByTestId("menu") !== null;
        cleanup();
        vi.useRealTimers();
        return open === !shouldClose;
      }),
    );
  });
});
