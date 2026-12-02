import { useState } from "react";
import type { Key } from "../../../i18n";
import { t, useT } from "../../../i18n";
import { type GateRule, gateApi, type RuleDraft } from "../../../lib/gateApi";
import {
  actionsOf,
  actionText,
  categories,
  categoryText,
  resultText,
  targetShown,
  targetStored,
} from "../../../lib/gateText";
import { Button } from "../../../ui/Button";
import { saving } from "../../../ui/toastStore";

const HINT: Record<string, Key> = {
  file: "gate.rules.targetFile",
  command: "gate.rules.targetCommand",
  browser: "gate.rules.targetBrowser",
  screen: "gate.rules.targetScreen",
  mcp: "gate.rules.targetMcp",
  attachment: "gate.rules.targetAttachment",
  secret: "gate.rules.targetSecret",
  tool: "gate.rules.targetTool",
};

function start(rule: GateRule | null): RuleDraft {
  return {
    category: rule?.category ?? "file",
    action: rule?.action ?? "read",
    target: rule?.target ?? "",
    machine: rule?.machine ?? "*",
    result: rule?.result ?? "ask",
    note: rule?.note ?? "",
    enabled: rule?.enabled ?? true,
  };
}

/** Add a rule, or edit one (FR-gate-20). A note written as `@code` is kept as it is. */
export function RuleDialog(props: {
  rule: GateRule | null;
  bot: number;
  onClose: () => void;
  onSaved: () => void;
}) {
  useT();
  const { rule, bot, onClose, onSaved } = props;
  const [d, setD] = useState<RuleDraft>(() => start(rule));
  const [busy, setBusy] = useState(false);
  const set = (p: Partial<RuleDraft>) => setD((x) => ({ ...x, ...p }));
  const pickCategory = (category: string) =>
    set({ category, action: actionsOf(category)[0] ?? "*" });

  async function save() {
    setBusy(true);
    const body = {
      ...d,
      target: targetStored(d.target),
      machine: d.machine.trim(),
    };
    const done = await saving(
      () => (rule ? gateApi.update(rule.id, body) : gateApi.add(bot, body)),
      t("gate.rules.title"),
    );
    setBusy(false);
    if (done) onSaved();
  }

  return (
    <div className="overlay">
      <div
        className="dialog gate-dialog"
        role="dialog"
        aria-label={
          rule ? t("gate.rules.dialogEdit") : t("gate.rules.dialogAdd")
        }
      >
        <h2>{rule ? t("gate.rules.dialogEdit") : t("gate.rules.dialogAdd")}</h2>
        <label className="field">
          <span>{t("gate.rules.category")}</span>
          <select
            value={d.category}
            onChange={(e) => pickCategory(e.target.value)}
          >
            {categories().map((c) => (
              <option key={c} value={c}>
                {categoryText(c)}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>{t("gate.rules.action")}</span>
          <select
            value={d.action}
            onChange={(e) => set({ action: e.target.value })}
          >
            <option value="*">{actionText("*")}</option>
            {actionsOf(d.category).map((a) => (
              <option key={a} value={a}>
                {actionText(a)}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>{t("gate.rules.target")}</span>
          <input
            aria-label={t("gate.rules.target")}
            value={targetShown(d.target)}
            onChange={(e) => set({ target: e.target.value })}
          />
          <small className="sub">
            {t(HINT[d.category] ?? "gate.rules.targetTool")}
          </small>
        </label>
        <label className="field">
          <span>{t("gate.rules.machine")}</span>
          <input
            value={d.machine}
            onChange={(e) => set({ machine: e.target.value })}
          />
        </label>
        <label className="field">
          <span>{t("gate.rules.result")}</span>
          <select
            value={d.result}
            onChange={(e) => set({ result: e.target.value })}
          >
            {["block", "ask", "allow"].map((r) => (
              <option key={r} value={r}>
                {resultText(r)}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>{t("gate.rules.note")}</span>
          <input
            value={d.note.startsWith("@") ? "" : d.note}
            placeholder={d.note.startsWith("@") ? d.note : ""}
            onChange={(e) => set({ note: e.target.value })}
          />
        </label>
        <div className="actions">
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button
            variant="primary"
            disabled={busy || !d.target.trim()}
            onClick={() => void save()}
          >
            {t("gate.rules.save")}
          </Button>
        </div>
      </div>
    </div>
  );
}
