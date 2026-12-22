import { beforeEach, describe, expect, it } from "vitest";
import { hasSeen, markSeen, nextTip, placeTip, resetSeen } from "./tipState";

beforeEach(resetSeen);

describe("seen flags", () => {
  it("remember a dismissed tip", () => {
    expect(hasSeen("reply")).toBe(false);
    markSeen("reply");
    expect(hasSeen("reply")).toBe(true);
    expect(hasSeen("send")).toBe(false);
  });
  it("still hold for the page load when storage throws", () => {
    const real = Storage.prototype.setItem;
    Storage.prototype.setItem = () => {
      throw new Error("blocked");
    };
    try {
      markSeen("send");
      expect(hasSeen("send")).toBe(true);
    } finally {
      Storage.prototype.setItem = real;
    }
  });
});

describe("nextTip", () => {
  const on = { hovered: true, hasAnswer: true, replySeenBefore: false };
  it("shows the reply tip on hover, once", () => {
    expect(nextTip(on, hasSeen)).toBe("reply");
    markSeen("reply");
    expect(nextTip(on, hasSeen)).toBeNull();
  });
  it("shows the send tip only on a later visit with an answer", () => {
    expect(nextTip({ ...on, hovered: false }, hasSeen)).toBeNull();
    markSeen("reply");
    const later = { hovered: false, hasAnswer: true, replySeenBefore: true };
    expect(nextTip(later, hasSeen)).toBe("send");
    expect(nextTip({ ...later, hasAnswer: false }, hasSeen)).toBeNull();
    markSeen("send");
    expect(nextTip(later, hasSeen)).toBeNull();
  });
});

describe("placeTip", () => {
  const view = { w: 1000, h: 800 };
  const size = { w: 240, h: 100 };
  it("stays 12px inside the viewport", () => {
    const p = placeTip(
      { left: 960, right: 990, top: 100, bottom: 120 },
      size,
      view,
    );
    expect(p.left).toBe(1000 - 240 - 12);
    expect(p.side).toBe("below");
    expect(p.arrow).toBeLessThanOrEqual(224);
    const q = placeTip(
      { left: 0, right: 20, top: 100, bottom: 120 },
      size,
      view,
    );
    expect(q.left).toBe(12);
  });
  it("goes above when there is no room below", () => {
    const p = placeTip(
      { left: 400, right: 440, top: 740, bottom: 780 },
      size,
      view,
    );
    expect(p.side).toBe("above");
    expect(p.top).toBe(740 - 10 - 100);
  });
  it("stands in the empty space beside the column when it fits there", () => {
    const column = { left: 100, right: 700, top: 700, bottom: 790 };
    const anchor = { left: 660, right: 690, top: 750, bottom: 780 };
    const p = placeTip(anchor, size, view, column);
    expect(p).toMatchObject({ side: "right", left: 710, top: 688 });
    expect(p.top + (p.arrow ?? 0)).toBe(765);
    const narrow = { ...column, right: 760 };
    expect(placeTip(anchor, size, view, narrow).side).toBe("above");
  });
});
