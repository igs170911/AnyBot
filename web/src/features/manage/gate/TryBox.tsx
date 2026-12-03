import { useState } from "react";
import type { Key } from "../../../i18n";
import { t, useT } from "../../../i18n";
import { gateApi, type Tried } from "../../../lib/gateApi";
import {
  actionText,
  categories,
  categoryText,
  gateError,
  resultText,
  ruleName,
  unreadableText,
  whatText,
} from "../../../lib/gateText";
import { Button } from "../../../ui/Button";
import { Select } from "../../../ui/Select";
import { StatusPill } from "../../../ui/StatusPill";
import { TextField } from "../../../ui/TextField";

const PLACEHOLDER: Record<string, Key> = {
  command: "gate.try.placeholderCommand",
  file: "gate.try.placeholderFile",
  browser: "gate.try.placeholderBrowser",
  screen: "gate.try.placeholderScreen",
  mcp: "gate.try.placeholderMcp",
  attachment: "gate.try.placeholderAttachment",
  secret: "gate.try.placeholderSecret",
  tool: "gate.try.placeholderTool",
};
const PILL = { block: "error", ask: "wait", allow: "ok" } as const;

/** One sentence: who decided, or why it asks. */
function reason(r: Tried): string {
  if (r.why === "allow_all") return t("gate.try.allowAll");
  if (r.why === "ask_all") return t("gate.try.askAll");
  if (r.why === "no_sandbox") return t("gate.try.noSandbox");
  if (r.why === "own_data") return t("gate.try.ownData");
  if (r.why === "unreadable")
    return t("gate.try.unreadable", { reason: unreadableText(r.unreadable) });
  if (r.rule) return t("gate.try.byRule", { rule: ruleName(r.rule) });
  return t("gate.try.noRule");
}

/** 「試試看」: type an action and see what the rules say, without doing it (FR-gate-21). */
export function TryBox({ bot }: { bot: number }) {
  useT();
  const [category, setCategory] = useState("command");
  const [action, setAction] = useState("read");
  const [text, setText] = useState("");
  const [result, setResult] = useState<Tried | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function go() {
    if (!text.trim()) return;
    setBusy(true);
    setError("");
    try {
      setResult(await gateApi.tryIt(bot, category, action, text));
    } catch (e) {
      setResult(null);
      setError(gateError(e instanceof Error ? e.message : ""));
    }
    setBusy(false);
  }

  return (
    <section className="gate-try" aria-label={t("gate.try.title")}>
      <h3 className="gate-try-title">{t("gate.try.title")}</h3>
      <p className="sub">{t("gate.try.hint")}</p>
      <form
        className="gate-try-form"
        onSubmit={(e) => {
          e.preventDefault();
          void go();
        }}
      >
        <Select
          label={t("gate.rules.category")}
          value={category}
          options={categories().map((c) => ({
            value: c,
            label: categoryText(c),
          }))}
          onChange={(c) => {
            setCategory(c);
            setResult(null);
          }}
        />
        {category === "file" ? (
          <Select
            label={t("gate.rules.action")}
            value={action}
            options={["read", "write", "delete"].map((a) => ({
              value: a,
              label: actionText(a),
            }))}
            onChange={setAction}
          />
        ) : null}
        <TextField
          aria-label={t("gate.try.title")}
          value={text}
          placeholder={t(PLACEHOLDER[category] ?? "gate.try.placeholderTool")}
          onChange={(e) => setText(e.target.value)}
        />
        <Button type="submit" variant="primary" disabled={busy || !text.trim()}>
          {busy ? t("gate.try.working") : t("gate.try.go")}
        </Button>
      </form>
      {error ? <p className="msg bad">{error}</p> : null}
      {result ? (
        <div className="gate-try-result" aria-live="polite">
          <p>
            <StatusPill status={PILL[result.outcome]}>
              {t(`gate.try.${result.outcome}`)}
            </StatusPill>{" "}
            {reason(result)}
          </p>
          {result.results.length > 1 ? (
            <ul>
              {result.results.map((r) => (
                <li key={`${r.category}|${r.action}|${r.target}`}>
                  <StatusPill status={PILL[r.outcome]}>
                    {resultText(r.outcome)}
                  </StatusPill>{" "}
                  <span className="sub">{whatText(r.category, r.action)}</span>{" "}
                  <code>{r.target}</code>
                  {r.rule ? (
                    <span className="sub"> · {ruleName(r.rule)}</span>
                  ) : null}
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
