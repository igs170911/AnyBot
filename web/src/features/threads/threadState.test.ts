import { describe, expect, it } from "vitest";
import type { ChatThread } from "../../lib/api";
import { ageLabel, statusOf } from "./threadState";

const t = (over: Partial<ChatThread>): ChatThread => ({
  id: 1,
  bot_id: 1,
  title: "",
  title_custom: null,
  state: "idle",
  running: false,
  archived: false,
  project: null,
  updated_ms: 0,
  forked_from: null,
  ...over,
});

describe("threadState", () => {
  it("status_prefers_busy_then_unread", () => {
    expect(statusOf(t({ state: "running", unread: true }), false, 0).kind).toBe(
      "running",
    );
    expect(statusOf(t({ state: "queued" }), true, 0).kind).toBe("queued");
    expect(statusOf(t({ state: "waiting" }), false, 0).kind).toBe("waiting");
    expect(statusOf(t({ unread: true }), false, 0).kind).toBe("unread");
    const failed = t({ failed: true, unread: true });
    expect(statusOf(failed, false, 0).kind).toBe("failed");
    expect(statusOf(failed, true, 0).kind).toBe("age");
    expect(statusOf(t({ unread: true }), true, 0).kind).toBe("age");
  });

  it("age_label_is_short", () => {
    expect(ageLabel(1000, 1000)).toBe("剛剛");
    expect(ageLabel(0, 5 * 60_000)).toBe("5 分鐘前");
    expect(ageLabel(0, 3 * 3_600_000)).toBe("3 小時前");
    expect(ageLabel(0, 30 * 3_600_000)).toBe("昨天");
    expect(ageLabel(0, 5 * 86_400_000)).toBe("5 天前");
  });
});
