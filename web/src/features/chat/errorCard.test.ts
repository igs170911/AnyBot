import { describe, expect, it } from "vitest";
import type { Provider } from "../../lib/api";
import { describeError, planRecovery } from "./errorCard";

const now = new Date(2026, 11, 2, 12, 0);
const at = (h: number, m: number) => new Date(2026, 11, 2, h, m).getTime();

const provider = (over: Partial<Provider> = {}): Provider =>
  ({
    id: 1,
    name: "Claude Code",
    mode: "agent",
    login: "claude login",
    plan: {
      at_ms: 0,
      text: null,
      rows: [
        {
          label: "5 小時",
          used_percent: 100,
          resets_at_ms: at(15, 50),
          reset_text: null,
          severity: "critical",
        },
      ],
    },
    ...over,
  }) as Provider;

describe("describeError", () => {
  it("says when a used-up plan recovers and offers the fallback first", () => {
    const c = describeError(
      { kind: "quota_exceeded", message: "額度用完了" },
      { provider: provider(), fallback: "Gemini CLI", now },
    );
    expect(c.title).toBe("Claude Code 的「5 小時」額度用完了");
    expect(c.detail).toBe("15:50 會恢復。也可以先用備用模型回答這一題。");
    expect(c.actions).toEqual(["fallback", "later", "usage"]);
  });

  it("leaves out the fallback and usage buttons when there is none", () => {
    const c = describeError(
      { kind: "quota_exceeded", message: "" },
      { provider: provider({ plan: null }), fallback: null, now },
    );
    expect(c.actions).toEqual(["later"]);
    expect(c.detail).toBeNull();
  });

  it("maps a temporary failure to a wait-and-retry card", () => {
    const c = describeError(
      { kind: "temporary", message: "" },
      { provider: provider({ plan: null }), fallback: null, now },
    );
    expect(c.title).toBe("Claude Code 暫時沒空");
    expect(c.actions).toEqual(["later"]);
  });

  it("asks an agent to log in again, and an API key to be replaced", () => {
    const agent = describeError(
      { kind: "auth_invalid", message: "" },
      { provider: provider(), fallback: null, now },
    );
    expect(agent.title).toBe("Claude Code 需要重新登入");
    expect(agent.detail).toContain("claude login");
    const api = describeError(
      { kind: "auth_invalid", message: "" },
      {
        provider: provider({ mode: "api", name: "OpenAI" }),
        fallback: null,
        now,
      },
    );
    expect(api.title).toBe("OpenAI 的金鑰不能用");
    expect(api.actions).toEqual(["retry", "models"]);
  });

  it("covers the other kinds and unknown ones", () => {
    const ctx = { provider: undefined, fallback: null, now };
    expect(describeError({ kind: "unreachable", message: "" }, ctx).title).toBe(
      "連不上 模型服務",
    );
    expect(
      describeError({ kind: "context_too_long", message: "" }, ctx).actions,
    ).toEqual([]);
    expect(
      describeError({ kind: "no_model", message: "x" }, ctx).actions,
    ).toEqual(["bot"]);
    expect(
      describeError({ kind: "interrupted", message: "" }, ctx).actions,
    ).toEqual(["retry"]);
    const other = describeError({ kind: null, message: "服務回了錯誤" }, ctx);
    expect(other.title).toBe("服務回了錯誤");
    expect(other.actions).toEqual(["retry"]);
  });
});

describe("planRecovery", () => {
  it("ignores a reset time that has already passed", () => {
    const p = provider();
    expect(planRecovery(p, now).resetAt).toBe("15:50");
    expect(planRecovery(p, new Date(2026, 11, 2, 16, 0)).resetAt).toBeNull();
  });
});
