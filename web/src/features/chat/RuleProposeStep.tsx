import { ShieldCheck } from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { type GateRule, gateApi } from "../../lib/gateApi";
import { gateError, proposalAsk } from "../../lib/gateText";
import { Button } from "../../ui/Button";
import "./loop.css";

/**
 * A propose_rule call: the Bot's rule waits as a candidate until the user says yes (09-2
 * FR-rule-8). The example it was made from is the rule's first test case; the rule must catch it
 * before it takes effect.
 */
export function RuleProposeStep(props: { ruleId: number; why: string }) {
  useT();
  const [rule, setRule] = useState<GateRule | null | undefined>(undefined);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    gateApi
      .rule(props.ruleId)
      .then(setRule)
      .catch(() => setRule(null));
  }, [props.ruleId]);

  async function decide(yes: boolean) {
    setBusy(true);
    setError("");
    try {
      setRule(
        await (yes
          ? gateApi.accept(props.ruleId)
          : gateApi.dismiss(props.ruleId)),
      );
    } catch (e) {
      setError(gateError(e instanceof Error ? e.message : ""));
    }
    setBusy(false);
  }

  if (rule === undefined) return null;
  if (rule === null) {
    return <span className="step-line">{t("gate.text.gone")}</span>;
  }
  const open = rule.status === "candidate";
  const example = rule.cases[0] ?? "";
  return (
    <section
      className="loop-card"
      aria-label={t("gate.text.line_label", { rule: proposalAsk(rule) })}
    >
      <ShieldCheck size={18} />
      <div className="loop-body">
        <b>{proposalAsk(rule)}</b>
        {props.why ? <p>{t("gate.text.askWhy", { why: props.why })}</p> : null}
        {example ? (
          <p>{t("gate.text.askExample", { example: example.slice(0, 160) })}</p>
        ) : null}
        {error ? <p className="msg bad">{error}</p> : null}
        {open ? (
          <div className="loop-actions">
            <Button
              size="sm"
              variant="primary"
              disabled={busy}
              onClick={() => void decide(true)}
            >
              {t("gate.text.yes")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={busy}
              onClick={() => void decide(false)}
            >
              {t("gate.text.no")}
            </Button>
          </div>
        ) : (
          <p className="sub">
            {rule.status === "active"
              ? t("gate.text.accepted")
              : t("gate.text.declined")}
          </p>
        )}
      </div>
    </section>
  );
}
