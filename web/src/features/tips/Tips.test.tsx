import {
  act,
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { Tips } from "./Tips";
import { hasSeen, markSeen, resetSeen } from "./tipState";

configure({ asyncUtilTimeout: 5000 });

beforeEach(() => {
  vi.useFakeTimers();
  resetSeen();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  document.body.innerHTML = "";
  resetSeen();
});

function answerRow() {
  document.body.insertAdjacentHTML(
    "beforeend",
    '<div class="msg-row"><div class="reply">hi</div><button class="hov">copy</button></div>',
  );
  return document.querySelector(".msg-row") as HTMLElement;
}
const hover = (el: Element) =>
  act(() => {
    el.dispatchEvent(new MouseEvent("pointerover", { bubbles: true }));
  });

describe("Tips", () => {
  it("shows the reply tip when hovering an answer and remembers the dismissal", () => {
    const row = answerRow();
    vi.spyOn(row, "matches");
    const orig = document.querySelector.bind(document);
    vi.spyOn(document, "querySelector").mockImplementation((s: string) =>
      s.includes(":hover") ? (row.querySelector(".hov") as Element) : orig(s),
    );
    render(<Tips />);
    expect(screen.queryByRole("status")).toBeNull();
    hover(row.querySelector(".reply") as Element);
    expect(screen.getByText(t("tips.replyTitle"))).toBeTruthy();
    expect(screen.getByText(t("tips.step", { n: 1, total: 2 }))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.gotIt") }));
    expect(screen.queryByRole("status")).toBeNull();
    expect(hasSeen("reply")).toBe(true);
  });

  it("the send tip appears on a later visit once an answer exists and points at the send button", () => {
    markSeen("reply");
    document.body.insertAdjacentHTML(
      "beforeend",
      '<div class="composer"><button class="round">go</button></div>',
    );
    answerRow();
    render(<Tips />);
    act(() => {
      vi.advanceTimersByTime(900);
    });
    expect(screen.getByText(t("tips.interjectTitle"))).toBeTruthy();
    // pressing the thing the tip points at counts as having read it
    act(() => {
      document
        .querySelector(".composer button")
        ?.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
    });
    expect(screen.queryByRole("status")).toBeNull();
    expect(hasSeen("send")).toBe(true);
  });

  it("shows nothing when no answer exists", () => {
    markSeen("reply");
    render(<Tips />);
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("touch pointers do not trigger the reply tip", () => {
    const row = answerRow();
    render(<Tips />);
    act(() => {
      const e = new MouseEvent("pointerover", { bubbles: true });
      Object.defineProperty(e, "pointerType", { value: "touch" });
      row.querySelector(".reply")?.dispatchEvent(e);
    });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("the tip goes away when its anchor leaves the page", () => {
    markSeen("reply");
    document.body.insertAdjacentHTML(
      "beforeend",
      '<div class="composer"><button class="round">go</button></div>',
    );
    answerRow();
    render(<Tips />);
    act(() => {
      vi.advanceTimersByTime(900);
    });
    expect(screen.getByRole("status")).toBeTruthy();
    document.querySelector(".composer")?.remove();
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    expect(screen.queryByRole("status")).toBeNull();
  });
});
