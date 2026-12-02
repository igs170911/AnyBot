import { t } from "../../../i18n";
import type { Provider } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import { planSummary } from "./plan";

export type Tone = "ok" | "bad" | "";

/** The pill of a service row: what the last test found. */
export function statusOf(p: Provider): { tone: Tone; text: string } {
  if (p.mode === "agent" && p.test_state) {
    return {
      ok: { tone: "ok", text: t("models.status.ok") },
      login: { tone: "bad", text: t("models.status.login") },
      missing: { tone: "", text: t("models.status.missing") },
      error: { tone: "bad", text: t("models.status.error") },
    }[p.test_state] as { tone: Tone; text: string };
  }
  if (p.last_test_ok === null)
    return { tone: "", text: t("models.status.untested") };
  return p.last_test_ok
    ? { tone: "ok", text: t("models.status.ok") }
    : { tone: "bad", text: t("models.status.unreachable") };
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
    if (p.test_state === "login" && p.login)
      return t("models.detail.runLogin", { cmd: p.login });
    if (p.test_state && p.test_state !== "ok" && p.test_message)
      return codedText(p.test_message);
    return planSummary(p) || (p.test_state ? "" : t("models.status.untested"));
  }
  const parts = [host(p.base_url)];
  if (p.has_key) parts.push(t("models.detail.keySet"));
  if (p.last_test_ok)
    parts.push(t("models.detail.modelCount", { n: p.model_count }));
  if (p.last_test_ok === false && p.test_message)
    parts.push(codedText(p.test_message));
  return parts.join(" · ");
}
