import { afterEach, describe, expect, it, vi } from "vitest";

afterEach(() => vi.unstubAllGlobals());

describe("applyTheme", () => {
  it("sets_data_theme_and_system_follows_the_os_live", async () => {
    vi.resetModules();
    let dark = false;
    let onChange: () => void = () => {};
    const add = vi.fn((_: string, f: () => void) => {
      onChange = f;
    });
    vi.stubGlobal("matchMedia", () => ({
      get matches() {
        return dark;
      },
      addEventListener: add,
    }));
    const { applyTheme, isThemeChoice } = await import("./theme");
    const theme = () => document.documentElement.dataset.theme;
    applyTheme("light");
    expect(theme()).toBe("light");
    applyTheme("system");
    expect(theme()).toBe("light");
    dark = true;
    onChange();
    expect(theme()).toBe("dark");
    applyTheme("light");
    expect(theme()).toBe("light");
    expect(add).toHaveBeenCalledTimes(1);
    expect(isThemeChoice("dark")).toBe(true);
    expect(isThemeChoice("blue")).toBe(false);
  });
});
