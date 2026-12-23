import { ShieldQuestion } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { t, useT } from "../../i18n";
import type { ApprovalCardData } from "../../lib/chatTypes";
import { type CardChoice, type CardRule, gateApi } from "../../lib/gateApi";
import { otherActions, plainDoing } from "../../lib/gatePlain";
import {
  gateError,
  machineText,
  minutesLeft,
  ruleName,
  targetShown,
  targetStored,
  unreadableText,
  whatText,
} from "../../lib/gateText";
import { machineOptions, useMachines } from "../../lib/useMachines";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import { StatusPill } from "../../ui/StatusPill";
import "./gateCard.css";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";

const OUTCOME = { block: "error", ask: "wait", allow: "ok" } as const;

/** Enter must not press a button of this card (FR-gate-13): only a click does. */
function noEnter(e: KeyboardEvent) {
  if (e.key === "Enter") e.preventDefault();
}

/** 「為什麼問你」 in words. */
function whyText(card: ApprovalCardData): string {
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

/**
 * The permission gate asks whether a call may run (FR-gate-12 to 14): a
 * sentence that says what the Bot wants to do, the exact command or path,
 * which machine, why it asks, and four buttons. The 「always」 buttons first show the drafted rule to edit.
 */
export function ApprovalCard(props: {
  card: ApprovalCardData;
  turnId: number | null;
  botName: string;
}) {
  useT();
  const { card, turnId, botName } = props;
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

  const doing = plainDoing(card, botName);
  const others = otherActions(card);
  const keys = card.drafts.map((d) => `${d.category}|${d.action}|${d.target}`);
  const phishing =
    card.warning === "phishing" || card.warning === "unknown_site";
  const canSave = rules.length > 0 && rules.every((r) => r.target.trim());
  return (
    <section className="gate-card" aria-label={t("gate.card.aria")}>
      <ShieldQuestion size={18} />
      <div className="gate-body">
        {phishing ? (
          <p className="gate-phishing" role="alert">
            {t(
              card.warning === "unknown_site"
                ? "gate.card.unknownSite"
                : "gate.card.phishing",
            )}
          </p>
        ) : null}
        <b>{doing.title}</b>
        {doing.object ? (
          <code className="gate-shown">{doing.object}</code>
        ) : null}
        {others.length > 0 ? (
          <ul className="gate-actions">
            {others.map((a) => (
              <li key={`${a.category}|${a.action}|${a.target}`}>
                <StatusPill status={OUTCOME[a.outcome as keyof typeof OUTCOME]}>
                  {t(`gate.result.${a.outcome as "ask"}`)}
                </StatusPill>
                <span className="gate-what">
                  {whatText(a.category, a.action)}
                </span>
                <code>{a.target}</code>
                {a.text ? <code>{`"${a.text}"`}</code> : null}
              </li>
            ))}
          </ul>
        ) : null}
        <dl className="gate-facts">
          <dt>{t("gate.card.where")}</dt>
          <dd>{machineText(card.machine)}</dd>
          <dt>{t("gate.card.why")}</dt>
          <dd>{whyText(card)}</dd>
        </dl>
        {doing.raw ? (
          <Disclosure title={t("gate.card.raw")}>
            <code className="gate-shown">{doing.raw}</code>
          </Disclosure>
        ) : null}
        {drafting ? (
          <div className="gate-draft">
            <b>{t("gate.card.draftTitle")}</b>
            <p>{t("gate.card.draftHint")}</p>
            <Drafts rules={rules} keys={keys} onChange={setRules} />
            <div className="loop-actions">
              <Button
                size="sm"
                variant={drafting === "allow" ? "primary" : "danger"}
                disabled={busy || !canSave}
                onKeyDown={noEnter}
                onClick={() =>
                  void send(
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
                onClick={() => setDrafting(null)}
              >
                {t("gate.card.back")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="loop-actions">
            <Button
              size="sm"
              variant="primary"
              disabled={busy}
              onKeyDown={noEnter}
              onClick={() => void send("allow_once")}
            >
              {t("gate.card.allowOnce")}
            </Button>
            {card.drafts.length > 0 &&
            card.allow_always !== false &&
            !phishing ? (
              <Button
                size="sm"
                disabled={busy}
                onKeyDown={noEnter}
                onClick={() => setDrafting("allow")}
              >
                {t("gate.card.allowAlways")}
              </Button>
            ) : null}
            <Button
              size="sm"
              variant="ghost"
              disabled={busy}
              onKeyDown={noEnter}
              onClick={() => void send("deny_once")}
            >
              {t("gate.card.denyOnce")}
            </Button>
            {card.drafts.length > 0 ? (
              <Button
                size="sm"
                variant="danger"
                disabled={busy}
                onKeyDown={noEnter}
                onClick={() => setDrafting("deny")}
              >
                {t("gate.card.denyAlways")}
              </Button>
            ) : null}
          </div>
        )}
        {error ? <p className="gate-error">{error}</p> : null}
        <p className="gate-note">
          {t("gate.card.timeout", {
            min: minutesLeft(card.deadline_ms, Date.now()),
          })}
        </p>
      </div>
    </section>
  );
}
