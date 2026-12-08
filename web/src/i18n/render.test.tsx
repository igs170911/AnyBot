import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { OfflineScreen } from "../features/shell/OfflineScreen";
import { setLang } from "./index";

afterEach(() => {
  cleanup();
  setLang("zh-TW");
});

describe("english rendering", () => {
  it("a_migrated_screen_shows_no_chinese_in_english", () => {
    setLang("en");
    const { container } = render(
      <OfflineScreen retry={() => Promise.resolve()} />,
    );
    expect(container.textContent).toContain("Try again");
    expect(container.textContent).not.toMatch(/[㐀-鿿]/);
  });

  it("the_same_screen_is_chinese_by_default", () => {
    const { container } = render(
      <OfflineScreen retry={() => Promise.resolve()} />,
    );
    expect(container.textContent).toMatch(/[㐀-鿿]/);
  });
});
