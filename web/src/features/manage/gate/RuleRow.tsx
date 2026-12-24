import { Check, Pencil, Trash2, Undo2, X } from "lucide-react";
import { getLang, t } from "../../../i18n";
import { type GateRule, gateApi } from "../../../lib/gateApi";
import {
  categoryText,
  condLine,
  howText,
  machineText,
  momentText,
  noteText,
  resultText,
  targetShown,
  whatText,
} from "../../../lib/gateText";
import { useMachines } from "../../../lib/useMachines";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { StatusPill } from "../../../ui/StatusPill";
import { Toggle } from "../../../ui/Toggle";
import { saving, toast } from "../../../ui/toastStore";

import { draftOf } from "./RuleDialog";

const PILL = { block: "error", ask: "wait", allow: "ok" } as const;

/** What the rule is called in the lists and the labels of its buttons. */
function titleOf(rule: GateRule): string {
  return rule.phase === "before" ? targetShown(rule.target) : condLine(rule);
}

function hitsText(rule: GateRule): string {
  if (rule.hits === 0) return t("gate.rules.never");
  const time = new Date(rule.last_hit_ms ?? 0).toLocaleString(getLang());
  return `${t("gate.rules.hits", { n: rule.hits })}${t("common.comma")}${t("gate.rules.lastHit", { time })}`;
}

function metaOf(rule: GateRule): (string | false)[] {
  if (rule.phase === "before") {
    return [
      // why it is there comes first; every action and every machine go without saying
      rule.note ? noteText(rule.note) : "",
      rule.action === "*"
        ? categoryText(rule.category)
        : whatText(rule.category, rule.action),
      rule.machine !== "*" && machineText(rule.machine),
      hitsText(rule),
    ];
  }
  return [
    momentText(rule.phase),
    rule.note && !rule.note.startsWith("@") ? rule.note : "",
    rule.status === "candidate" &&
      t("gate.text.candidateNote", { n: rule.cases.length }),
    hitsText(rule),
    rule.version > 1 && t("gate.text.version", { n: rule.version }),
  ];
}

function pillOf(rule: GateRule) {
  if (rule.phase === "before") {
    return (
      <StatusPill status={PILL[rule.result]}>
        {resultText(rule.result)}
      </StatusPill>
    );
  }
  if (rule.status === "candidate") {
    return <StatusPill status="wait">{t("gate.text.candidate")}</StatusPill>;
  }
  return <StatusPill status="ok">{howText(rule.how)}</StatusPill>;
}

/** One rule of the list, a permission rule or a rule about text. */
export function RuleRow(props: {
  rule: GateRule;
  edit: () => void;
  changed: () => void;
}) {
  const { rule, edit, changed } = props;
  // machine names load once so the row can show the alias, not the id
  useMachines();
  const name = titleOf(rule);
  const run = async (call: () => Promise<unknown>) => {
    if (await saving(call, t("gate.rules.title"))) changed();
  };
  // The rule is gone for good, so undo adds it again (a new id, hits start over).
  const removeRule = async () => {
    if (!(await saving(() => gateApi.remove(rule.id), t("gate.rules.title"))))
      return;
    changed();
    toast.undoable(t("gate.rules.removed", { name }), () => {
      gateApi
        .add(rule.bot_id, draftOf(rule))
        .then(changed)
        .catch(() => toast.failed(t("gate.rules.restoreFailed")));
    });
  };
  const candidate = rule.status === "candidate";
  const items = [
    ...(candidate
      ? [
          {
            icon: Check,
            label: `${t("gate.text.yes")}${t("common.colon")}${name}`,
            onSelect: () => void run(() => gateApi.accept(rule.id)),
          },
          {
            icon: X,
            label: `${t("gate.text.no")}${t("common.colon")}${name}`,
            onSelect: () => void run(() => gateApi.dismiss(rule.id)),
          },
        ]
      : []),
    ...(rule.can_restore
      ? [
          {
            icon: Undo2,
            label: `${t("gate.text.restore")}${t("common.colon")}${name}`,
            onSelect: () => void run(() => gateApi.restore(rule.id)),
          },
        ]
      : []),
    {
      icon: Trash2,
      label: `${t("gate.rules.remove")}${t("common.colon")}${name}`,
      danger: true,
      onSelect: () => void removeRule(),
    },
  ];
  return (
    <li
      className="gate-rule"
      data-off={!rule.enabled || rule.status === "dismissed"}
      data-rule={rule.id}
    >
      <ListRow
        title={name}
        meta={metaOf(rule)}
        status={pillOf(rule)}
        actions={
          <RowActions
            toggle={
              candidate ? undefined : (
                <Toggle
                  label={`${rule.enabled ? t("gate.rules.on") : t("gate.rules.off")}${t("common.colon")}${name}`}
                  on={rule.enabled}
                  onChange={() =>
                    void run(() =>
                      gateApi.update(rule.id, {
                        ...rule,
                        enabled: !rule.enabled,
                      }),
                    )
                  }
                />
              )
            }
            primary={{
              icon: Pencil,
              label: `${t("gate.rules.edit")}${t("common.colon")}${name}`,
              onClick: edit,
            }}
            items={items}
          />
        }
      />
    </li>
  );
}
