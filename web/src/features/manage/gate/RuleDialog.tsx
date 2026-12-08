import { useState } from "react";
import type { Key } from "../../../i18n";
import { t, useT } from "../../../i18n";
import {
  type GateRule,
  gateApi,
  type Phase,
  type RuleDraft,
} from "../../../lib/gateApi";
import {
  actionsOf,
  actionText,
  categories,
  categoryText,
  MOMENTS,
  machineText,
  momentText,
  resultText,
  targetShown,
  targetStored,
} from "../../../lib/gateText";
import { machineOptions, useMachines } from "../../../lib/useMachines";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Select } from "../../../ui/Select";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";
import { TextRuleFields } from "./TextRuleFields";

const HINT: Record<string, Key> = {
  file: "gate.rules.targetFile",
  command: "gate.rules.targetCommand",
  browser: "gate.rules.targetBrowser",
  screen: "gate.rules.targetScreen",
  mcp: "gate.rules.targetMcp",
  attachment: "gate.rules.targetAttachment",
  secret: "gate.rules.targetSecret",
  tool: "gate.rules.targetTool",
  bot: "gate.rules.targetBot",
};

export function draftOf(rule: GateRule | null): RuleDraft {
  return {
    category: rule?.category ?? "file",
    action: rule?.action ?? "read",
    target: rule?.target ?? "",
    machine: rule?.machine ?? "*",
    result: rule?.result ?? "ask",
    note: rule?.note ?? "",
    enabled: rule?.enabled ?? true,
    phase: rule?.phase ?? "before",
    how: rule?.how ?? "",
    replace: rule?.replace ?? "",
    status: rule?.status ?? "active",
    cases: rule?.cases ?? [],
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
  const [d, setD] = useState<RuleDraft>(() => draftOf(rule));
  const [busy, setBusy] = useState(false);
  const machines = useMachines();
  const set = (p: Partial<RuleDraft>) => setD((x) => ({ ...x, ...p }));
  const pickCategory = (category: string) =>
    set({ category, action: actionsOf(category)[0] ?? "*" });
  const text = d.phase !== "before";
  // a rule about text keeps the category `text`; a permission rule goes back to a file rule
  const pickMoment = (phase: Phase) =>
    phase === "before"
      ? set({ phase, category: "file", action: "read", target: "", how: "" })
      : set({
          phase,
          category: "text",
          action: "simplified",
          target: "*",
          how: "fix",
          result: "allow",
        });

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

  const title = rule ? t("gate.rules.dialogEdit") : t("gate.rules.dialogAdd");
  return (
    <Dialog
      title={title}
      label={title}
      onClose={onClose}
      confirm={{
        label: t("gate.rules.save"),
        disabled: busy || !d.target.trim(),
        onClick: () => void save(),
      }}
    >
      <FieldRow label={t("gate.text.moment_label")} stacked>
        <Select
          label={t("gate.text.moment_label")}
          value={d.phase ?? "before"}
          options={MOMENTS.map((m) => ({ value: m, label: momentText(m) }))}
          onChange={pickMoment}
        />
      </FieldRow>
      {text ? (
        <TextRuleFields d={d} set={set} />
      ) : (
        <>
          <FieldRow label={t("gate.rules.category")} stacked>
            <Select
              label={t("gate.rules.category")}
              value={d.category}
              options={categories().map((c) => ({
                value: c,
                label: categoryText(c),
              }))}
              onChange={pickCategory}
            />
          </FieldRow>
          <FieldRow label={t("gate.rules.action")} stacked>
            <Select
              label={t("gate.rules.action")}
              value={d.action}
              options={["*", ...actionsOf(d.category)].map((a) => ({
                value: a,
                label: actionText(a),
              }))}
              onChange={(action) => set({ action })}
            />
          </FieldRow>
          <FieldRow label={t("gate.rules.target")} stacked>
            <div className="gate-target">
              <TextField
                aria-label={t("gate.rules.target")}
                value={targetShown(d.target)}
                onChange={(e) => set({ target: e.target.value })}
              />
              <small className="sub">
                {t(HINT[d.category] ?? "gate.rules.targetTool")}
              </small>
            </div>
          </FieldRow>
          <FieldRow label={t("gate.rules.machine")} stacked>
            <Select
              label={t("gate.rules.machine")}
              value={d.machine}
              options={machineOptions(machines, d.machine, machineText)}
              onChange={(machine) => set({ machine })}
            />
          </FieldRow>
          <FieldRow label={t("gate.rules.result")} stacked>
            <Select
              label={t("gate.rules.result")}
              value={d.result}
              options={["block", "ask", "allow"].map((r) => ({
                value: r,
                label: resultText(r),
              }))}
              onChange={(result) => set({ result })}
            />
          </FieldRow>
        </>
      )}
      <FieldRow label={t("gate.rules.note")} stacked>
        <TextField
          aria-label={t("gate.rules.note")}
          value={d.note.startsWith("@") ? "" : d.note}
          placeholder={d.note.startsWith("@") ? d.note : ""}
          onChange={(e) => set({ note: e.target.value })}
        />
      </FieldRow>
    </Dialog>
  );
}
