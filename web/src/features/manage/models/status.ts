import type { Provider } from "../../../lib/api";
import { planSummary } from "./plan";

export type Tone = "ok" | "bad" | "";

/** The pill of a service row: what the last test found. */
export function statusOf(p: Provider): { tone: Tone; text: string } {
  if (p.mode === "agent" && p.test_state) {
    return {
      ok: { tone: "ok", text: "可以用" },
      login: { tone: "bad", text: "沒登入" },
      missing: { tone: "", text: "沒安裝" },
      error: { tone: "bad", text: "出錯了" },
    }[p.test_state] as { tone: Tone; text: string };
  }
  if (p.last_test_ok === null) return { tone: "", text: "還沒測試" };
  return p.last_test_ok
    ? { tone: "ok", text: "可以用" }
    : { tone: "bad", text: "連不上" };
}

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/** The one line under the name: address and models, or why it failed. */
export function detailOf(p: Provider): string {
  if (p.mode === "agent") {
    if (p.test_state === "login" && p.login) return `請在主機上執行 ${p.login}`;
    if (p.test_state && p.test_state !== "ok" && p.test_message)
      return p.test_message;
    return planSummary(p) || (p.test_state ? "" : "還沒測試");
  }
  const parts = [host(p.base_url)];
  if (p.has_key) parts.push("api key 已設定");
  if (p.last_test_ok) parts.push(`${p.model_count} 個模型`);
  if (p.last_test_ok === false && p.test_message) parts.push(p.test_message);
  return parts.join(" · ");
}
