import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { PHRASE_MS, PHRASES, StatusText } from "./StatusText";

afterEach(() => vi.useRealTimers());

describe("StatusText", () => {
  // FR-chat-33
  it("rotates the thinking phrases every 3 seconds and shimmers", () => {
    vi.useFakeTimers();
    const { container } = render(<StatusText mood="think" />);
    const el = () => container.querySelector(".shimmer");
    expect(el()?.textContent).toBe(t(PHRASES.think[0]));
    act(() => {
      vi.advanceTimersByTime(PHRASE_MS);
    });
    expect(el()?.textContent).toBe(t(PHRASES.think[1]));
    act(() => {
      vi.advanceTimersByTime(PHRASE_MS * 2);
    });
    expect(el()?.textContent).toBe(t(PHRASES.think[0]));
  });
  it("uses the writing phrases while typing", () => {
    const { container } = render(<StatusText mood="type" />);
    expect(container.querySelector(".shimmer")?.textContent).toBe(
      t(PHRASES.type[0]),
    );
  });
  // FR-chat-33
  it("is bold and still when not working", () => {
    const { container } = render(<StatusText mood="done" />);
    expect(container.querySelector(".shimmer")).toBeNull();
    expect(container.querySelector("b")?.textContent).toBe("完成");
  });
});
