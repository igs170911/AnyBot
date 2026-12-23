import { type KeyboardEvent, useState } from "react";
import { t, useT } from "../../i18n";
import type { ApprovalCardData } from "../../lib/chatTypes";
import { type CardChoice, type CardRule, gateApi } from "../../lib/gateApi";
import {
  gateError,
  machineText,
  ruleName,
  targetShown,
  targetStored,
  unreadableText,
  whatText,
} from "../../lib/gateText";
import { machineOptions, useMachines } from "../../lib/useMachines";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";
import "./gateCard.css";

/** What answering one approval needs, however it is drawn. */
export function useApproval(card: ApprovalCardData, turnId: number | null) {
  // names of the machines come with the page: the card shows 「在 nas 上」, not a number
  useMachines();
  const [drafting, setDrafting] = useState<"allow" | "deny" | null>(null);
  const [rules, setRules] = useState<CardRule[]>(card.drafts);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function send(choice: CardChoice, saved: CardRule[] = []) {
    if (turnId === null) return;
    setBusy(true);
    setError("");
    try {
      await gateApi.answer(card.thread_id, turnId, card.id, choice, saved);
    } catch (e) {
      setError(gateError(e instanceof Error ? e.message : ""));
      setBusy(false);
    }
  }

  const doubtful =
    card.warning === "phishing" || card.warning === "unknown_site";
  return {
    card,
    busy,
    error,
    drafting,
    setDrafting,
    rules,
    setRules,
    send,
    canDeny: card.drafts.length > 0,
    canAllow:
      card.drafts.length > 0 && card.allow_always !== false && !doubtful,
  };
}

export type Approval = ReturnType<typeof useApproval>;

/** The red line of a site that may not be what it says. */
export function SiteWarning({ card }: { card: ApprovalCardData }) {
  useT();
  if (card.warning !== "phishing" && card.warning !== "unknown_site")
    return null;
  return (
    <p className="gate-phishing" role="alert">
      {t(
        card.warning === "unknown_site"
          ? "gate.card.unknownSite"
          : "gate.card.phishing",
      )}
    </p>
  );
}

/** Each thing of the call that has to be agreed to: what is done, to what. */
export function Actions({ of }: { of: ApprovalCardData["actions"] }) {
  return (
    <ul className="gate-actions">
      {of.map((a) => (
        <li key={`${a.category}|${a.action}|${a.target}`}>
          <span className="gate-what">{whatText(a.category, a.action)}</span>
          <code>{a.target}</code>
          {a.text ? <code>{`"${a.text}"`}</code> : null}
        </li>
      ))}
    </ul>
  );
}

/** 「永遠允許這類」 and 「永遠擋掉這類」: both first show the rule they would save. */
export function AlwaysButton(props: { of: Approval; what: "allow" | "deny" }) {
  useT();
  const { of, what } = props;
  if (!(what === "allow" ? of.canAllow : of.canDeny)) return null;
  return (
    <Button
      size="sm"
      variant={what === "allow" ? "secondary" : "danger"}
      disabled={of.busy}
      onKeyDown={noEnter}
      onClick={() => of.setDrafting(what)}
    >
      {t(what === "allow" ? "gate.card.allowAlways" : "gate.card.denyAlways")}
    </Button>
  );
}

/** The rule an 「always」 would save, to edit before it is. */
export function DraftForm({ of }: { of: Approval }) {
  useT();
  const { card, drafting, rules, busy } = of;
  if (!drafting) return null;
  const keys = card.drafts.map((d) => `${d.category}|${d.action}|${d.target}`);
  const canSave = rules.length > 0 && rules.every((r) => r.target.trim());
  return (
    <div className="gate-draft">
      <b>{t("gate.card.draftTitle")}</b>
      <p>{t("gate.card.draftHint")}</p>
      <Drafts rules={rules} keys={keys} onChange={of.setRules} />
      <div className="loop-actions">
        <Button
          size="sm"
          variant={drafting === "allow" ? "primary" : "danger"}
          disabled={busy || !canSave}
          onKeyDown={noEnter}
          onClick={() =>
            void of.send(
              drafting === "allow" ? "allow_always" : "deny_always",
              rules,
            )
          }
        >
          {drafting === "allow"
            ? t("gate.card.saveAllow")
            : t("gate.card.saveBlock")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onKeyDown={noEnter}
          onClick={() => of.setDrafting(null)}
        >
          {t("gate.card.back")}
        </Button>
      </div>
    </div>
  );
}

/** Enter must not press a button of this card (FR-gate-13): only a click does. */
export function noEnter(e: KeyboardEvent) {
  if (e.key === "Enter") e.preventDefault();
}

/** 「為什麼問你」 in words. */
export function whyText(card: ApprovalCardData): string {
  switch (card.why) {
    case "rule":
      return t("gate.why.rule", {
        rule: card.rule ? ruleName(card.rule) : "",
      });
    case "unreadable":
      return t("gate.why.unreadable", {
        reason: unreadableText(card.unreadable),
      });
    case "ask_all":
      return t("gate.why.ask_all");
    case "no_sandbox":
      return t("gate.why.no_sandbox");
    case "loosen":
      return t("gate.why.loosen");
    case "error":
      return t("gate.why.error");
    default:
      return t("gate.why.no_rule");
  }
}

/** The rules of the card as the user edits them before saving. */
function Drafts(props: {
  rules: CardRule[];
  /** What each rule was when the card came (unique), as its key. */
  keys: string[];
  onChange: (r: CardRule[]) => void;
}) {
  const { rules, keys, onChange } = props;
  const machines = useMachines();
  const edit = (i: number, p: Partial<CardRule>) =>
    onChange(rules.map((r, n) => (n === i ? { ...r, ...p } : r)));
  return (
    <ul className="gate-drafts">
      {rules.map((r, i) => (
        <li key={keys[i]}>
          <span className="gate-what">{whatText(r.category, r.action)}</span>
          <TextField
            aria-label={t("gate.card.target")}
            value={targetShown(r.target)}
            onChange={(e) => edit(i, { target: targetStored(e.target.value) })}
          />
          <Select
            label={t("gate.card.machine")}
            value={r.machine}
            onChange={(machine) => edit(i, { machine })}
            options={machineOptions(machines, r.machine, machineText)}
          />
        </li>
      ))}
    </ul>
  );
}
