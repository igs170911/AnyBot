import { Plus, X } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../../i18n";
import { t, useT } from "../../../i18n";
import type { RuleDraft } from "../../../lib/gateApi";
import {
  CONDITIONS,
  condText,
  FIXABLE,
  HOWS,
  howText,
} from "../../../lib/gateText";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { Select } from "../../../ui/Select";
import { TextArea } from "../../../ui/TextArea";
import { TextField } from "../../../ui/TextField";

/** The fields of a rule about text: what it looks for, what it does, and the texts it must catch. */
export function TextRuleFields(props: {
  d: RuleDraft;
  set: (p: Partial<RuleDraft>) => void;
}) {
  useT();
  const { d, set } = props;
  const [draft, setDraft] = useState("");
  const phase = d.phase ?? "reply";
  const how = d.how ?? "fix";
  const cases = d.cases ?? [];
  const conds = CONDITIONS.filter((c) => c !== "model" || phase === "reply");
  const hows = HOWS.filter(
    (h) =>
      (h !== "fix" || FIXABLE.includes(d.action)) &&
      (phase === "reply" || (h !== "retry" && h !== "ask")),
  );
  const add = () => {
    const text = draft.trim();
    if (text && !cases.includes(text)) set({ cases: [...cases, text] });
    setDraft("");
  };
  return (
    <>
      <FieldRow label={t("gate.text.cond_label")} stacked>
        <Select
          label={t("gate.text.cond_label")}
          value={d.action}
          options={conds.map((c) => ({ value: c, label: condText(c) }))}
          onChange={(action) =>
            set({
              action,
              how: FIXABLE.includes(action) || how !== "fix" ? how : "flag",
            })
          }
        />
      </FieldRow>
      <FieldRow label={t("gate.rules.target")} stacked>
        <div className="gate-target">
          <TextField
            aria-label={t("gate.rules.target")}
            value={d.target}
            onChange={(e) => set({ target: e.target.value })}
          />
          <small className="sub">
            {t(`gate.text.value.${d.action}` as Key)}
          </small>
        </div>
      </FieldRow>
      <FieldRow label={t("gate.text.how_label")} stacked>
        <Select
          label={t("gate.text.how_label")}
          value={hows.includes(how as (typeof HOWS)[number]) ? how : "flag"}
          options={hows.map((h) => ({ value: h, label: howText(h) }))}
          onChange={(h) => set({ how: h })}
        />
      </FieldRow>
      {how === "fix" && (d.action === "contains" || d.action === "pattern") ? (
        <FieldRow label={t("gate.text.replace")} stacked>
          <div className="gate-target">
            <TextField
              aria-label={t("gate.text.replace")}
              value={d.replace ?? ""}
              onChange={(e) => set({ replace: e.target.value })}
            />
            <small className="sub">{t("gate.text.replaceHint")}</small>
          </div>
        </FieldRow>
      ) : null}
      <FieldRow label={t("gate.text.cases")} stacked>
        <div className="gate-cases">
          <small className="sub">{t("gate.text.casesHint")}</small>
          <ul className="gate-case-list">
            {cases.map((c) => (
              <li key={c}>
                <span className="gate-case-text">{c}</span>
                <IconButton
                  icon={X}
                  label={t("gate.text.caseRemove")}
                  onClick={() => set({ cases: cases.filter((x) => x !== c) })}
                />
              </li>
            ))}
          </ul>
          <TextArea
            aria-label={t("gate.text.cases")}
            rows={2}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
          />
          <IconButton
            icon={Plus}
            label={t("gate.text.caseAdd")}
            disabled={!draft.trim()}
            onClick={add}
          />
        </div>
      </FieldRow>
    </>
  );
}
