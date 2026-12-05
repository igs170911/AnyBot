import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { LiveState } from "../../lib/browserLive";
import { BrowserToolbar } from "./BrowserToolbar";

const state: LiveState = {
  live: true,
  url: "http://a.test/",
  title: "店",
  tabs: [
    { id: "t1", title: "店", url: "http://a.test/", current: false },
    { id: "t2", title: "登入", url: "http://b.test/login", current: true },
  ],
};

const bar = () => {
  const drive = vi.fn();
  render(<BrowserToolbar state={state} drive={drive} />);
  return drive;
};

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(cleanup);

describe("BrowserToolbar", () => {
  // #532: a typed address that was not opened says why, in the person's language
  it("says_why_a_typed_address_was_not_opened", () => {
    const refused = `@i18n:${JSON.stringify({
      code: "browser_url_denied",
      params: { url: "https://nope.example/", why: "x" },
    })}`;
    render(<BrowserToolbar state={{ ...state, refused }} drive={vi.fn()} />);
    expect(
      screen.getByRole("alert").textContent?.includes(
        t("err.browser_url_denied", {
          url: "https://nope.example/",
          why: "x",
        }),
      ),
    ).toBe(true);
    cleanup();
    bar();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  // FR-br-14
  it("back_forward_and_reload_are_inputs", () => {
    const drive = bar();
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.bar.back") }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.bar.forward") }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.bar.reload") }),
    );
    expect(drive.mock.calls.map((c) => c[0])).toEqual([
      { type: "nav", op: "back" },
      { type: "nav", op: "forward" },
      { type: "nav", op: "reload" },
    ]);
  });

  // FR-br-14
  it("the_address_shows_the_page_and_enter_goes_to_what_was_typed", () => {
    const drive = bar();
    const field = screen.getByRole("textbox", {
      name: t("threads.live.bar.address"),
    }) as HTMLInputElement;
    expect(field.value).toBe("http://a.test/");
    fireEvent.change(field, { target: { value: "b.test/x" } });
    expect(field.value).toBe("b.test/x");
    fireEvent.submit(field);
    expect(drive).toHaveBeenCalledWith({
      type: "nav",
      op: "go",
      url: "b.test/x",
    });
    // sent: the field shows the page again
    expect(field.value).toBe("http://a.test/");
  });

  // FR-br-13
  it("the_tab_list_switches_and_closes", () => {
    const drive = bar();
    fireEvent.click(
      screen.getByRole("button", {
        name: t("threads.live.bar.tabs", { n: 2 }),
      }),
    );
    fireEvent.click(screen.getByRole("menuitem", { name: /店/ }));
    expect(drive).toHaveBeenCalledWith({ type: "tab", op: "switch", id: "t1" });
    fireEvent.click(
      screen.getByRole("button", {
        name: t("threads.live.bar.tabs", { n: 2 }),
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: /關閉分頁.*登入/ }));
    expect(drive).toHaveBeenLastCalledWith({
      type: "tab",
      op: "close",
      id: "t2",
    });
  });

  // #550: 「在我的電腦上開這頁，我自己登入」 is the last line of the menu, where it can be done
  it("offers_to_open_the_page_in_the_persons_own_window_last_in_the_menu", () => {
    const own = vi.fn();
    render(<BrowserToolbar state={state} drive={vi.fn()} ownWindow={own} />);
    const tabs = t("threads.live.bar.tabs", { n: 2 });
    fireEvent.click(screen.getByRole("button", { name: tabs }));
    const items = screen.getAllByRole("menuitem");
    expect(items.at(-1)?.textContent).toContain(t("threads.live.ownWindow"));
    fireEvent.click(items.at(-1) as HTMLElement);
    expect(own).toHaveBeenCalledTimes(1);
    cleanup();
    bar();
    fireEvent.click(screen.getByRole("button", { name: tabs }));
    expect(
      screen.queryByRole("menuitem", { name: t("threads.live.ownWindow") }),
    ).toBeNull();
  });
});
