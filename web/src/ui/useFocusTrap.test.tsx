import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useFocusTrap } from "./useFocusTrap";

function Dialog({
  active,
  withButtons = true,
}: {
  active: boolean;
  withButtons?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useFocusTrap(ref, active);
  return (
    <div>
      <button type="button">outside</button>
      <div ref={ref}>
        {withButtons && (
          <>
            <button type="button">first</button>
            <button type="button">middle</button>
            <button type="button" disabled>
              off
            </button>
            <button type="button">last</button>
          </>
        )}
      </div>
    </div>
  );
}

beforeEach(() => {
  // jsdom has no layout: say every element is rendered
  vi.spyOn(HTMLElement.prototype, "offsetParent", "get").mockReturnValue(
    document.body,
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
const tab = (shiftKey = false) =>
  fireEvent.keyDown(document, { key: "Tab", shiftKey });
const focused = () => document.activeElement?.textContent;

describe("useFocusTrap", () => {
  it("moves_focus_in_when_opened_and_back_when_closed", () => {
    const { rerender } = render(<Dialog active={false} />);
    screen.getByText("outside").focus();
    rerender(<Dialog active={true} />);
    expect(focused()).toBe("first");
    rerender(<Dialog active={false} />);
    expect(focused()).toBe("outside");
  });

  it("tab_wraps_from_last_to_first_and_shift_tab_from_first_to_last", () => {
    render(<Dialog active={true} />);
    screen.getByText("last").focus();
    tab();
    expect(focused()).toBe("first");
    tab(true);
    expect(focused()).toBe("last");
  });

  it("tab_in_the_middle_is_left_to_the_browser", () => {
    render(<Dialog active={true} />);
    screen.getByText("middle").focus();
    const notStopped = fireEvent.keyDown(document, { key: "Tab" });
    expect(notStopped).toBe(true);
    expect(focused()).toBe("middle");
  });

  it("focus_that_escaped_is_pulled_back", () => {
    render(<Dialog active={true} />);
    screen.getByText("outside").focus();
    tab();
    expect(focused()).toBe("first");
    screen.getByText("outside").focus();
    tab(true);
    expect(focused()).toBe("last");
  });

  it("other_keys_and_an_empty_dialog_do_nothing", () => {
    render(<Dialog active={true} withButtons={false} />);
    screen.getByText("outside").focus();
    fireEvent.keyDown(document, { key: "a" });
    tab();
    expect(focused()).toBe("outside");
  });

  it("an_inactive_trap_lets_tab_through", () => {
    render(<Dialog active={false} />);
    screen.getByText("outside").focus();
    expect(fireEvent.keyDown(document, { key: "Tab" })).toBe(true);
  });
});
