import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { ModeLine } from "./ModeLine";
import { ToastHost, ToastView } from "./Toast";
import { currentToasts, resetToasts, toast } from "./toastStore";
import { useMedia } from "./useMedia";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

describe("useMedia", () => {
  it("follows_the_query_as_it_changes", () => {
    let listener: () => void = () => {};
    const mq = {
      matches: false,
      addEventListener: (_: string, f: () => void) => {
        listener = f;
      },
      removeEventListener: vi.fn(),
    };
    vi.stubGlobal(
      "matchMedia",
      vi.fn(() => mq),
    );
    const { result, unmount } = renderHook(() =>
      useMedia("(max-width: 720px)"),
    );
    expect(result.current).toBe(false);
    mq.matches = true;
    act(() => listener());
    expect(result.current).toBe(true);
    unmount();
    expect(mq.removeEventListener).toHaveBeenCalled();
  });

  it("a render before the change event already sees the new answer", () => {
    const mq = {
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    };
    vi.stubGlobal(
      "matchMedia",
      vi.fn(() => mq),
    );
    const { result, rerender } = renderHook(() =>
      useMedia("(max-width: 720px)"),
    );
    expect(result.current).toBe(false);
    // the window became narrow; something else renders before the event
    mq.matches = true;
    rerender();
    expect(result.current).toBe(true);
  });
});

describe("ModeLine", () => {
  it("shows_the_mode_and_links_to_the_bots_settings", () => {
    const onLeave = vi.fn();
    render(
      <ModeLine
        id={4}
        settings={{
          "bot.permission_mode": { value: "allow_all", source: "bot" },
        }}
        onLeave={onLeave}
      />,
    );
    expect(screen.getByText(t("gate.mode.allow_all"))).toBeTruthy();
    const link = screen.getByText(t("gate.mode.drawerLink"));
    expect(link.getAttribute("href")).toBe("#/manage/bot/4");
    fireEvent.click(link);
    expect(onLeave).toHaveBeenCalled();
  });

  it("an_unknown_or_missing_mode_reads_as_rules", () => {
    const { container, rerender } = render(<ModeLine id={1} settings={{}} />);
    expect(
      container.querySelector("[data-mode]")?.getAttribute("data-mode"),
    ).toBe("rules");
    rerender(
      <ModeLine
        id={1}
        settings={{ "bot.permission_mode": { value: "weird", source: "x" } }}
      />,
    );
    expect(
      container.querySelector("[data-mode]")?.getAttribute("data-mode"),
    ).toBe("rules");
    rerender(
      <ModeLine
        id={1}
        settings={{ "bot.permission_mode": { value: "ask_all", source: "x" } }}
      />,
    );
    expect(screen.getByText(t("gate.mode.ask_all"))).toBeTruthy();
  });
});

describe("Toast", () => {
  it("the_host_shows_the_current_toast_and_retry_dismisses_and_reruns", () => {
    const retry = vi.fn();
    render(<ToastHost />);
    act(() => toast.failed("斷線", retry));
    expect(screen.getByText(/斷線/)).toBeTruthy();
    fireEvent.click(screen.getByText(t("ui.toast.retry")));
    expect(retry).toHaveBeenCalledTimes(1);
    expect(currentToasts()).toHaveLength(0);
  });

  it("an_undoable_toast_offers_undo_which_dismisses_and_runs_it", () => {
    const undo = vi.fn();
    render(<ToastHost />);
    act(() => toast.undoable("已刪除 Ann", undo));
    fireEvent.click(screen.getByText(t("ui.toast.undo")));
    expect(undo).toHaveBeenCalledTimes(1);
    expect(currentToasts()).toHaveLength(0);
  });

  it("a_saved_toast_has_no_retry_button", () => {
    render(<ToastView toast={{ id: 1, kind: "saved", text: "OK" }} />);
    expect(screen.getByText("OK")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
