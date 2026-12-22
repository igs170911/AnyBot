import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  currentToasts,
  reasonOf,
  resetToasts,
  saving,
  toast,
} from "./toastStore";

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  resetToasts();
  vi.useRealTimers();
});

describe("toast store", () => {
  it("shows 已儲存 and removes it by itself", () => {
    toast.saved();
    expect(currentToasts()[0]).toMatchObject({ kind: "saved", text: "已儲存" });
    vi.advanceTimersByTime(3000);
    expect(currentToasts()).toHaveLength(0);
  });

  it("names what was saved", async () => {
    await saving(async () => 1, "模型改成 Claude Code");
    expect(currentToasts()[0]?.text).toBe("已儲存：模型改成 Claude Code");
  });

  it("says what was done as it is, with no 已儲存 in front", () => {
    toast.done("已刪除 2 個");
    expect(currentToasts()[0]).toMatchObject({
      kind: "saved",
      text: "已刪除 2 個",
    });
  });

  // INV-undo-1
  it("a 復原 stays when something else is said; the newest is first, three at most", () => {
    toast.undoable("a", () => undefined);
    toast.undoable("b", () => undefined);
    toast.saved();
    toast.failed("x");
    expect(currentToasts().map((x) => x.text)).toEqual(["沒存上：x", "b", "a"]);
    toast.undoable("c", () => undefined);
    toast.undoable("d", () => undefined);
    expect(currentToasts().map((x) => x.text)).toEqual(["d", "c", "b"]);
  });

  it("keeps one toast: the newest replaces the old", () => {
    toast.saved();
    toast.failed("連不到主機");
    expect(currentToasts()).toHaveLength(1);
    expect(currentToasts()[0]?.text).toBe("沒存上：連不到主機");
  });

  it("saving toasts success and returns the value", async () => {
    expect(await saving(async () => 7)).toBe(7);
    expect(currentToasts()[0]?.kind).toBe("saved");
  });

  it("saving toasts the reason on failure and the retry runs it again", async () => {
    let n = 0;
    const run = async () => {
      n += 1;
      if (n === 1) throw new Error("名稱不能空白");
      return "ok";
    };
    expect(await saving(run)).toBeUndefined();
    const t = currentToasts()[0];
    expect(t).toMatchObject({ kind: "error", text: "沒存上：名稱不能空白" });
    t?.retry?.();
    await vi.advanceTimersByTimeAsync(0);
    expect(n).toBe(2);
    expect(currentToasts()[0]?.kind).toBe("saved");
  });

  it("reasonOf falls back to a plain sentence", () => {
    expect(reasonOf(null)).toBe("連不到主機");
    expect(reasonOf("太長")).toBe("太長");
  });
});
