import { Plus, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { onServerEvent } from "../../../lib/eventStream";
import { type GateRule, gateApi } from "../../../lib/gateApi";
import { gateError, MOMENTS, momentText } from "../../../lib/gateText";
import { Button } from "../../../ui/Button";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { Section } from "../../../ui/Section";
import { Select } from "../../../ui/Select";
import { Skeleton } from "../../../ui/Skeleton";
import { RuleDialog } from "./RuleDialog";
import { RuleRow } from "./RuleRow";
import { TryBox } from "./TryBox";
import { TryText } from "./TryText";
import "./gate.css";

type Show = "all" | "candidate" | (typeof MOMENTS)[number];

/**
 * The rules of a Bot: the permission rules (the moment before it acts) and the rules about text (`bot` is its id; 0 is the template new Bots
 * copy), with the 「試試看」 box. `mode` is the Bot's permission mode, which
 * is changed in the card above (FR-gate-1).
 */
export function RulesPanel(props: { bot: number; mode?: string }) {
  useT();
  const { bot, mode } = props;
  const [rules, setRules] = useState<GateRule[] | null>(null);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState<GateRule | "new" | null>(null);
  const [show, setShow] = useState<Show>("all");
  const template = bot === 0;

  const load = useCallback(() => {
    gateApi
      .rules(bot)
      .then((r) => {
        setRules(r.rules);
        setError("");
      })
      .catch((e) => setError(gateError(e instanceof Error ? e.message : "")));
  }, [bot]);
  useEffect(load, [load]);
  // another tab, or an approval card that grew a rule
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "gate.rules_changed" && (e.bot_id ?? 0) === bot) load();
      }),
    [bot, load],
  );

  const shown = (rules ?? []).filter((r) =>
    show === "all"
      ? true
      : show === "candidate"
        ? r.status === "candidate"
        : r.phase === show && r.status !== "candidate",
  );
  return (
    <Section
      title={template ? t("gate.rules.templateTitle") : t("gate.rules.title")}
      label={t("gate.rules.list")}
      hint={template ? t("gate.rules.templateIntro") : t("gate.rules.intro")}
      action={
        <Button size="sm" onClick={() => setEditing("new")}>
          <Plus size={16} />
          {t("gate.rules.add")}
        </Button>
      }
    >
      {mode === "allow_all" ? (
        <p className="gate-banner danger">{t("gate.rules.modeAllowAll")}</p>
      ) : null}
      {mode === "ask_all" ? (
        <p className="gate-banner">{t("gate.rules.modeAskAll")}</p>
      ) : null}
      {error ? (
        <ErrorNote text={error || t("gate.rules.loadFailed")} retry={load} />
      ) : null}
      {rules === null && !error ? <Skeleton rows={3} /> : null}
      <div className="gate-filter">
        <Select
          label={t("gate.text.moment_label")}
          value={show}
          options={[
            { value: "all", label: t("gate.text.filterAll") },
            ...MOMENTS.map((m) => ({ value: m, label: momentText(m) })),
            { value: "candidate", label: t("gate.text.filterCandidate") },
          ]}
          onChange={setShow}
        />
      </div>
      {rules && shown.length === 0 ? (
        <EmptyState icon={ShieldCheck} text={t("gate.rules.empty")} />
      ) : null}
      <ul className="gate-rules">
        {shown.map((r) => (
          <RuleRow
            key={r.id}
            rule={r}
            edit={() => setEditing(r)}
            changed={load}
          />
        ))}
      </ul>
      <TryBox bot={bot} />
      <TryText bot={bot} />
      {editing ? (
        <RuleDialog
          rule={editing === "new" ? null : editing}
          bot={bot}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            load();
          }}
        />
      ) : null}
    </Section>
  );
}
