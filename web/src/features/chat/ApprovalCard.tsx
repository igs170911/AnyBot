import { ShieldQuestion } from "lucide-react";
import { t, useT } from "../../i18n";
import type { ApprovalCardData } from "../../lib/chatTypes";
import { otherActions, plainDoing } from "../../lib/gatePlain";
import { machineText, minutesLeft } from "../../lib/gateText";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import {
  Actions,
  AlwaysButton,
  DraftForm,
  noEnter,
  SiteWarning,
  useApproval,
  whyText,
} from "./approvalParts";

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
  const { card, botName } = props;
  const it = useApproval(card, props.turnId);
  const doing = plainDoing(card, botName);
  const others = otherActions(card);
  return (
    <section className="gate-card" aria-label={t("gate.card.aria")}>
      <ShieldQuestion size={18} />
      <div className="gate-body">
        <SiteWarning card={card} />
        <b>{doing.title}</b>
        {doing.object ? (
          <code className="gate-shown">{doing.object}</code>
        ) : null}
        <dl className="gate-facts">
          {others.length > 0 ? (
            <>
              <dt>{t("gate.card.parts")}</dt>
              <dd>
                <Actions of={others} />
              </dd>
            </>
          ) : null}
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
        {it.drafting ? (
          <DraftForm of={it} />
        ) : (
          <div className="loop-actions">
            <Button
              size="sm"
              variant="primary"
              disabled={it.busy}
              onKeyDown={noEnter}
              onClick={() => void it.send("allow_once")}
            >
              {t("gate.card.allowOnce")}
            </Button>
            <AlwaysButton of={it} what="allow" />
            <Button
              size="sm"
              variant="ghost"
              disabled={it.busy}
              onKeyDown={noEnter}
              onClick={() => void it.send("deny_once")}
            >
              {t("gate.card.denyOnce")}
            </Button>
            <AlwaysButton of={it} what="deny" />
          </div>
        )}
        {it.error ? <p className="gate-error">{it.error}</p> : null}
        <p className="gate-note">
          {t("gate.card.timeout", {
            min: minutesLeft(card.deadline_ms, Date.now()),
          })}
        </p>
      </div>
    </section>
  );
}
