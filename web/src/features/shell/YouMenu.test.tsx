import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import type { Install } from "./InstallCard";
import { YouMenu } from "./YouMenu";

const baseInstall = (over: Partial<Install> = {}): Install => ({
  state: "prompt",
  showCard: false,
  showMenu: true,
  closeCard: vi.fn(),
  start: vi.fn().mockResolvedValue(undefined),
  dialog: null,
  closeDialog: vi.fn(),
  ...over,
});

beforeEach(() => {
  localStorage.clear();
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: vi.fn().mockReturnValue({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    }),
  });
});

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("YouMenu", () => {
  it("renames account, syncs across tabs, opens notify dialog, triggers install, and logs out", async () => {
    const net = fakeApi({
      "POST /auth/logout": { ok: true },
      "GET /push/status": { enabled: false, supported: false },
    });
    const install = baseInstall();
    const loggedOut = vi.fn();

    render(<YouMenu install={install} loggedOut={loggedOut} />);

    // Open menu and rename account via Enter
    fireEvent.click(screen.getByRole("button", { name: t("shell.you.name") }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.you.rename") }),
    );
    const input = screen.getByPlaceholderText(t("shell.you.renamePlaceholder"));
    // the Enter that picks a word of an input method does not save half a name
    fireEvent.change(input, { target: { value: "ㄉㄢ" } });
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    fireEvent.keyDown(input, { key: "Enter", keyCode: 229 });
    expect(localStorage.getItem("anybot.user.name")).toBeNull();
    expect(document.contains(input)).toBe(true);
    fireEvent.change(input, { target: { value: "Daniel" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(localStorage.getItem("anybot.user.name")).toBe("Daniel");
    expect(screen.getByRole("button", { name: /Daniel/ })).toBeTruthy();

    // Clearing the name restores default label
    fireEvent.click(screen.getByRole("button", { name: /Daniel/ }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.you.rename") }),
    );
    const input2 = screen.getByPlaceholderText(
      t("shell.you.renamePlaceholder"),
    );
    fireEvent.change(input2, { target: { value: "   " } });
    fireEvent.click(screen.getByRole("button", { name: t("shell.you.save") }));
    expect(localStorage.getItem("anybot.user.name")).toBeNull();
    expect(
      screen.getByRole("button", { name: t("shell.you.name") }),
    ).toBeTruthy();

    // Storage event updates displayed name
    localStorage.setItem("anybot.user.name", "Alice");
    act(() => {
      window.dispatchEvent(
        new StorageEvent("storage", { key: "anybot.user.name" }),
      );
    });
    expect(screen.getByRole("button", { name: /Alice/ })).toBeTruthy();

    // Open notifications dialog
    fireEvent.click(screen.getByRole("button", { name: /Alice/ }));
    fireEvent.click(
      screen.getByRole("menuitem", {
        name: new RegExp(t("shell.you.notify")),
      }),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.close") }));

    // Trigger install action
    fireEvent.click(screen.getByRole("button", { name: /Alice/ }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.you.install") }),
    );
    expect(install.start).toHaveBeenCalledTimes(1);

    // Log out
    fireEvent.click(screen.getByRole("button", { name: /Alice/ }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.you.logout") }),
    );
    await waitFor(() => {
      expect(net.called("POST /auth/logout")).toHaveLength(1);
      expect(loggedOut).toHaveBeenCalledTimes(1);
    });
  });
});
