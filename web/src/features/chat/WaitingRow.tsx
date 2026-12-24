import { type ReactNode, useState } from "react";
import { t, useT } from "../../i18n";
import type { ApprovalCardData, LoopCard } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { otherActions, plainDoing } from "../../lib/gatePlain";
import { machineText, minutesLeft } from "../../lib/gateText";
import { isEnter } from "../../lib/ime";
import type { Decision } from "../../lib/loopApi";
import { Button } from "../../ui/Button";
import { DecideChoices, DecideRow } from "../../ui/DecideRow";
import { Disclosure } from "../../ui/Disclosure";
import { TextArea } from "../../ui/TextArea";
import {
  Actions,
  AlwaysButton,
  DraftForm,
  noEnter,
  SiteWarning,
  useApproval,
  whyText,
} from "./approvalParts";
import { StuckCard } from "./LoopCards";
import { limitTitle } from "./stepState";
import "./waitingRow.css";

/** What the list knows about the conversation that waits. */
export type WaitingAbout = {
  /** The face of the Bot. */
  lead: ReactNode;
  botName: string;
  /** What the conversation is called. */
  topic: string;
  /** 「等了 4 分鐘」 */
  since: string;
  href: string;
};

type Row = {
  about: WaitingAbout;
  onDecide: (d: Decision) => void;
};

/** An approval: whatever it would touch is in sight before the buttons are; the rest is one click away. */
function ApprovalRow(props: {
  about: WaitingAbout;
  card: ApprovalCardData;
  turnId: number | null;
}) {
  useT();
  const { about, card } = props;
  const it = useApproval(card, props.turnId);
  const doing = plainDoing(card, about.botName);
  // the commands are in the line that is shown whole
  const others = otherActions(card).filter((a) => a.category !== "command");
  const local = card.machine === "host";
  return (
    <DecideRow
      lead={about.lead}
      title={doing.ask}
      meta={[
        about.botName,
        about.topic,
        !local && machineText(card.machine),
        about.since,
      ]}
      href={about.href}
      label={t("gate.card.aria")}
      answers={
        it.drafting ? undefined : (
          <>
            <Button
              variant="primary"
              disabled={it.busy}
              onKeyDown={noEnter}
              onClick={() => void it.send("allow_once")}
            >
              {t("gate.card.allowOnce")}
            </Button>
            <Button
              disabled={it.busy}
              onKeyDown={noEnter}
              onClick={() => void it.send("deny_once")}
            >
              {t("gate.card.deny")}
            </Button>
          </>
        )
      }
    >
      <SiteWarning card={card} />
      {doing.object ? <code className="gate-shown">{doing.object}</code> : null}
      {others.length > 0 ? <Actions of={others} /> : null}
      {it.error ? <p className="gate-error">{it.error}</p> : null}
      {it.drafting ? (
        <DraftForm of={it} />
      ) : (
        <Disclosure title={t("gate.card.details")}>
          <dl className="gate-facts">
            <dt>{t("gate.card.where")}</dt>
            <dd>{machineText(card.machine)}</dd>
            <dt>{t("gate.card.why")}</dt>
            <dd>{whyText(card)}</dd>
          </dl>
          {doing.raw ? <code className="gate-shown">{doing.raw}</code> : null}
          <div className="loop-actions">
            <AlwaysButton of={it} what="allow" />
            <AlwaysButton of={it} what="deny" />
          </div>
          <p className="gate-note">
            {t("gate.card.timeout", {
              min: minutesLeft(card.deadline_ms, Date.now()),
            })}
          </p>
        </Disclosure>
      )}
    </DecideRow>
  );
}

/** A box for an answer in the person's own words: the chat is not on this page. */
function OwnAnswer({ onAnswer }: { onAnswer: (text: string) => void }) {
  const [text, setText] = useState("");
  return (
    <div className="loop-teach">
      <TextArea
        aria-label={t("chat.loop.askOwn")}
        value={text}
        rows={1}
        onChange={(e) => {
          // grows with what is typed, so no drag handle is needed
          e.target.style.height = "auto";
          e.target.style.height = `${e.target.scrollHeight}px`;
          setText(e.target.value);
        }}
        onKeyDown={(e) => {
          if (isEnter(e) && !e.shiftKey) {
            e.preventDefault();
            if (text.trim() !== "") onAnswer(text);
          }
        }}
        placeholder={t("chat.loop.askOwn")}
      />
      <Button
        size="sm"
        variant="primary"
        disabled={text.trim() === ""}
        onClick={() => onAnswer(text)}
      >
        {t("chat.loop.send")}
      </Button>
    </div>
  );
}

function AskRow(props: Row & { card: Extract<LoopCard, { kind: "ask" }> }) {
  useT();
  const { about, card, onDecide } = props;
  const answer = (text: string) => onDecide({ decision: "answer", text });
  return (
    <DecideRow
      lead={about.lead}
      title={codedText(card.question)}
      meta={[about.botName, about.topic, about.since]}
      href={about.href}
      label={t("chat.loop.askTitle", { name: about.botName })}
    >
      {card.choices.length > 0 ? (
        <DecideChoices
          items={card.choices.map((c) => ({ key: c, text: codedText(c) }))}
          onPick={(i) => answer(card.choices[i] ?? "")}
        >
          <a className="ui-decide-open" href={about.href}>
            {t("now.open")}
          </a>
        </DecideChoices>
      ) : (
        <OwnAnswer onAnswer={answer} />
      )}
    </DecideRow>
  );
}

function LimitRow(props: Row & { card: Extract<LoopCard, { kind: "limit" }> }) {
  useT();
  const { about, onDecide } = props;
  return (
    <DecideRow
      lead={about.lead}
      title={limitTitle(props.card.steps)}
      meta={[about.botName, about.topic, about.since]}
      href={about.href}
      label={t("chat.loop.limitLabel")}
      answers={
        <>
          <Button
            variant="primary"
            onClick={() => onDecide({ decision: "continue" })}
          >
            {t("chat.loop.resume")}
          </Button>
          <Button onClick={() => onDecide({ decision: "stop" })}>
            {t("chat.loop.stop")}
          </Button>
        </>
      }
    />
  );
}

/**
 * What a conversation waits at, as one row of a list (the 「現在」 page). The chat's own cards
 * (`TurnCard`) say the same with more room; both answer through the same calls.
 */
export function WaitingRow(
  props: Row & { card: LoopCard; turnId: number | null },
) {
  useT();
  const { card, about, onDecide } = props;
  switch (card.kind) {
    case "approve":
      return (
        <ApprovalRow
          key={card.id}
          about={about}
          card={card}
          turnId={props.turnId}
        />
      );
    case "ask":
      return (
        <AskRow key={card.id} about={about} card={card} onDecide={onDecide} />
      );
    case "limit":
      return <LimitRow about={about} card={card} onDecide={onDecide} />;
    case "stuck":
      return (
        <DecideRow
          lead={about.lead}
          title={about.topic}
          meta={[about.botName, about.since]}
          href={about.href}
        >
          <div className="waiting-stuck">
            <StuckCard card={card} onDecide={onDecide} />
          </div>
        </DecideRow>
      );
    default: {
      const never: never = card;
      return never;
    }
  }
}
