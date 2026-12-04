import {
  Hourglass,
  LifeBuoy,
  MessageCircleQuestionMark,
  MonitorPlay,
  RotateCcw,
} from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { browserLiveApi } from "../../lib/browserLive";
import type { LoopCard, ResumeTool } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { openBrowserLive, openScreenLive } from "../../lib/liveStore";
import type { Decision } from "../../lib/loopApi";
import { screenLiveApi } from "../../lib/screenLive";
import { Button } from "../../ui/Button";
import { ChoiceList } from "../../ui/ChoiceList";
import { ApprovalCard } from "./ApprovalCard";
import { limitTitle, methodLetter, resumeLine } from "./steps";
import "./loop.css";
import { TextArea } from "../../ui/TextArea";

type Card = Extract<LoopCard, { kind: "limit" }>;
type Stuck = Extract<LoopCard, { kind: "stuck" }>;
type Ask = Extract<LoopCard, { kind: "ask" }>;

/** 「已經做了 8,000 步，要繼續嗎？」 */
export function LimitCard(props: {
  card: Card;
  onDecide: (d: Decision) => void;
}) {
  useT();
  return (
    <section className="loop-card" aria-label={t("chat.loop.limitLabel")}>
      <Hourglass size={18} />
      <div className="loop-body">
        <b>{limitTitle(props.card.steps)}</b>
        <p>{t("chat.loop.limitBody")}</p>
        <div className="loop-actions">
          <Button
            size="sm"
            variant="primary"
            onClick={() => props.onDecide({ decision: "continue" })}
          >
            {t("chat.loop.resume")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => props.onDecide({ decision: "stop" })}
          >
            {t("chat.loop.stop")}
          </Button>
        </div>
      </div>
    </section>
  );
}

function Fact({ label, text }: { label: string; text: string }) {
  return text ? (
    <p>
      <span className="loop-label">{label}</span>
      {text}
    </p>
  ) : null;
}

/** The Bot is going in circles: what it found, other ways, and 「我來教你」. */
export function StuckCard(props: {
  card: Stuck;
  onDecide: (d: Decision) => void;
}) {
  useT();
  const { card, onDecide } = props;
  const [teaching, setTeaching] = useState(false);
  const [text, setText] = useState("");
  return (
    <section className="loop-card" aria-label={t("chat.loop.stuckLabel")}>
      <LifeBuoy size={18} />
      <div className="loop-body">
        <b>{t("chat.loop.stuck")}</b>
        <p className="loop-why">{codedText(card.reason)}</p>
        <Fact label={t("chat.loop.where")} text={codedText(card.summary)} />
        <Fact label={t("chat.loop.tried")} text={card.tried} />
        <Fact label={t("chat.loop.why")} text={card.why} />
        <Fact label={t("chat.loop.need")} text={card.need} />
        {card.methods.length > 0 ? (
          <ul className="loop-methods">
            {card.methods.map((m, i) => (
              <li key={m}>
                <Button
                  size="sm"
                  variant={i === 0 ? "primary" : "secondary"}
                  onClick={() => onDecide({ decision: "method", index: i })}
                >
                  {t("chat.loop.method", { letter: methodLetter(i) })}
                </Button>
                <span>{m}</span>
              </li>
            ))}
          </ul>
        ) : null}
        {teaching ? (
          <div className="loop-teach">
            <TextArea
              aria-label={t("chat.loop.teachLabel")}
              value={text}
              rows={3}
              onChange={(e) => setText(e.target.value)}
              placeholder={t("chat.loop.teachLabel")}
            />
            <Button
              size="sm"
              variant="primary"
              disabled={text.trim() === ""}
              onClick={() => onDecide({ decision: "teach", text })}
            >
              {t("chat.loop.send")}
            </Button>
          </div>
        ) : null}
        <div className="loop-actions">
          {teaching ? null : (
            <Button size="sm" onClick={() => setTeaching(true)}>
              {t("chat.loop.teach")}
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onDecide({ decision: "stop" })}
          >
            {t("chat.loop.stop")}
          </Button>
        </div>
      </div>
    </section>
  );
}

/** The Bot's question (FR-chat-16): click a choice, or answer in your own words. */
export function AskCard(props: {
  card: Ask;
  botName: string;
  /** The conversation, to see whether the Bot has a browser tab to show. */
  threadId?: number | null;
  onDecide: (d: Decision) => void;
}) {
  useT();
  const { card, onDecide, threadId } = props;
  const [text, setText] = useState("");
  // a question asked while the Bot has a page open, or the screen of a machine, may be about it (a login): offer the live view
  const [live, setLive] = useState<(() => void) | null>(null);
  useEffect(() => {
    if (!threadId) return;
    browserLiveApi
      .status(threadId)
      .then((s) => s.live && setLive(() => openBrowserLive))
      .catch(() => undefined);
    screenLiveApi
      .ofThread(threadId)
      .then((s) => {
        const id = s.machine?.id;
        if (id !== undefined) setLive(() => () => openScreenLive(id));
      })
      .catch(() => undefined);
  }, [threadId]);
  const title = t("chat.loop.askTitle", { name: props.botName });
  const answer = (a: string) => onDecide({ decision: "answer", text: a });
  return (
    <section className="loop-card ask-card" aria-label={title}>
      <MessageCircleQuestionMark size={18} />
      <div className="loop-body">
        <p>{title}</p>
        <b className="ask-question">{codedText(card.question)}</b>
        {card.choices.length > 0 ? (
          <ChoiceList
            label={title}
            items={card.choices.map((c) => ({ key: c, text: codedText(c) }))}
            onPick={(i) => answer(card.choices[i] ?? "")}
          />
        ) : null}
        {live ? (
          <div className="ask-live">
            <Button size="sm" onClick={live}>
              <MonitorPlay size={16} aria-hidden="true" />
              {t("threads.live.open")}
            </Button>
          </div>
        ) : null}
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
              if (
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                if (text.trim() !== "") answer(text);
              }
            }}
            placeholder={t("chat.loop.askOwn")}
          />
          <Button
            size="sm"
            variant="primary"
            disabled={text.trim() === ""}
            onClick={() => answer(text)}
          >
            {t("chat.loop.send")}
          </Button>
        </div>
      </div>
    </section>
  );
}

/** A turn a restart cut off: what may have been half done, and 「繼續」. */
export function ResumeCard(props: {
  tools: ResumeTool[];
  onResume?: () => void;
}) {
  useT();
  return (
    <section className="loop-card" aria-label={t("chat.loop.cutLabel")}>
      <RotateCcw size={18} />
      <div className="loop-body">
        <b>{t("chat.loop.cutTitle")}</b>
        <p>{t("chat.loop.cutBody")}</p>
        {props.tools.length > 0 ? (
          <ul className="loop-half">
            {props.tools.map((t) => (
              <li key={`${t.name}${t.state}`}>{resumeLine(t)}</li>
            ))}
          </ul>
        ) : null}
        {props.onResume ? (
          <div className="loop-actions">
            <Button size="sm" variant="primary" onClick={props.onResume}>
              {t("chat.loop.resume")}
            </Button>
          </div>
        ) : null}
      </div>
    </section>
  );
}

/** The card a turn waits at: an approval, the step limit, being stuck, or a question. */
export function TurnCard(props: {
  card: LoopCard;
  turnId: number | null;
  botName: string;
  threadId?: number | null;
  onDecide: (d: Decision) => void;
}) {
  const { card, onDecide } = props;
  if (card.kind === "approve")
    return (
      <ApprovalCard card={card} turnId={props.turnId} botName={props.botName} />
    );
  if (card.kind === "limit")
    return <LimitCard card={card} onDecide={onDecide} />;
  if (card.kind === "ask")
    return (
      <AskCard
        card={card}
        botName={props.botName}
        threadId={props.threadId}
        onDecide={onDecide}
      />
    );
  return <StuckCard card={card} onDecide={onDecide} />;
}
