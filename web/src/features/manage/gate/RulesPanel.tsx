import { Pencil, Plus, ShieldCheck, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { getLang, t, useT } from "../../../i18n";
import { onServerEvent } from "../../../lib/eventStream";
import { type GateRule, gateApi } from "../../../lib/gateApi";
import {
  gateError,
  machineText,
  noteText,
  resultText,
  targetShown,
  whatText,
} from "../../../lib/gateText";
import { useMachines } from "../../../lib/useMachines";
import { Button } from "../../../ui/Button";
import { EmptyState } from "../../../ui/EmptyState";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { StatusPill } from "../../../ui/StatusPill";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
import { RuleDialog } from "./RuleDialog";
import { TryBox } from "./TryBox";
import "./gate.css";

const PILL = { block: "error", ask: "wait", allow: "ok" } as const;

function Row(props: { rule: GateRule; edit: () => void; changed: () => void }) {
  const { rule, edit, changed } = props;
  useMachines();
  async function flip() {
    const body = { ...rule, enabled: !rule.enabled };
    if (
      await saving(() => gateApi.update(rule.id, body), t("gate.rules.title"))
    )
      changed();
  }
  async function remove() {
    if (await saving(() => gateApi.remove(rule.id), t("gate.rules.title")))
      changed();
  }
  return (
    <li className="gate-rule" data-off={!rule.enabled} data-rule={rule.id}>
      <ListRow
        title={targetShown(rule.target)}
        meta={[
          whatText(rule.category, rule.action),
          machineText(rule.machine),
          rule.note ? noteText(rule.note) : "",
          rule.hits > 0
            ? `${t("gate.rules.hits", { n: rule.hits })}${t("common.comma")}${t(
                "gate.rules.lastHit",
                {
                  time: new Date(rule.last_hit_ms ?? 0).toLocaleString(
                    getLang(),
                  ),
                },
              )}`
            : t("gate.rules.never"),
        ]}
        status={
          <StatusPill status={PILL[rule.result]}>
            {resultText(rule.result)}
          </StatusPill>
        }
        actions={
          <RowActions
            toggle={
              <Toggle
                label={`${rule.enabled ? t("gate.rules.on") : t("gate.rules.off")}${t("common.colon")}${whatText(rule.category, rule.action)} ${targetShown(rule.target)}`}
                on={rule.enabled}
                onChange={() => void flip()}
              />
            }
            primary={{
              icon: Pencil,
              label: `${t("gate.rules.edit")}${t("common.colon")}${targetShown(rule.target)}`,
              onClick: edit,
            }}
            items={[
              {
                icon: Trash2,
                label: `${t("gate.rules.remove")}${t("common.colon")}${targetShown(rule.target)}`,
                danger: true,
                onSelect: () => void remove(),
              },
            ]}
          />
        }
      />
    </li>
  );
}

/**
 * The permission rules of a Bot (`bot` is its id; 0 is the template new Bots
 * copy), with the 「試試看」 box. `mode` is the Bot's permission mode, which
 * is changed in the card above (FR-gate-1).
 */
export function RulesPanel(props: { bot: number; mode?: string }) {
  useT();
  const { bot, mode } = props;
  const [rules, setRules] = useState<GateRule[] | null>(null);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState<GateRule | "new" | null>(null);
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
        <p className="msg bad">{error || t("gate.rules.loadFailed")}</p>
      ) : null}
      {rules && rules.length === 0 ? (
        <EmptyState icon={ShieldCheck} text={t("gate.rules.empty")} />
      ) : null}
      <ul className="gate-rules">
        {(rules ?? []).map((r) => (
          <Row key={r.id} rule={r} edit={() => setEditing(r)} changed={load} />
        ))}
      </ul>
      <TryBox bot={bot} />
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
