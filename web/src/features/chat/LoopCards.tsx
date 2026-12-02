import { Hourglass, LifeBuoy, RotateCcw } from "lucide-react";
import { useState } from "react";
import type { LoopCard, ResumeTool } from "../../lib/chatTypes";
import type { Decision } from "../../lib/loopApi";
import { Button } from "../../ui/Button";
import { ApprovalCard } from "./ApprovalCard";
import { limitTitle, methodLetter, resumeLine } from "./steps";
import "./loop.css";

type Card = Extract<LoopCard, { kind: "limit" }>;
type Stuck = Extract<LoopCard, { kind: "stuck" }>;

/** 「已經做了 8,000 步，要繼續嗎？」 */
export function LimitCard(props: {
  card: Card;
  onDecide: (d: Decision) => void;
}) {
  return (
    <section className="loop-card" aria-label="步數上限">
      <Hourglass size={18} />
      <div className="loop-body">
        <b>{limitTitle(props.card.steps)}</b>
        <p>按繼續會再給它一輪的步數；停止就在這裡結束。</p>
        <div className="loop-actions">
          <Button
            size="sm"
            variant="primary"
            onClick={() => props.onDecide({ decision: "continue" })}
          >
            繼續
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => props.onDecide({ decision: "stop" })}
          >
            停止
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
  const { card, onDecide } = props;
  const [teaching, setTeaching] = useState(false);
  const [text, setText] = useState("");
  return (
    <section className="loop-card" aria-label="卡住了">
      <LifeBuoy size={18} />
      <div className="loop-body">
        <b>卡住了</b>
        <p className="loop-why">{card.reason}</p>
        <Fact label="卡在哪" text={card.summary} />
        <Fact label="試過什麼" text={card.tried} />
        <Fact label="為什麼沒用" text={card.why} />
        <Fact label="需要你幫忙" text={card.need} />
        {card.methods.length > 0 ? (
          <ul className="loop-methods">
            {card.methods.map((m, i) => (
              <li key={m}>
                <Button
                  size="sm"
                  variant={i === 0 ? "primary" : "secondary"}
                  onClick={() => onDecide({ decision: "method", index: i })}
                >
                  用方法 {methodLetter(i)}
                </Button>
                <span>{m}</span>
              </li>
            ))}
          </ul>
        ) : null}
        {teaching ? (
          <div className="loop-teach">
            <textarea
              aria-label="告訴它該怎麼做"
              value={text}
              rows={3}
              onChange={(e) => setText(e.target.value)}
              placeholder="告訴它該怎麼做"
            />
            <Button
              size="sm"
              variant="primary"
              disabled={text.trim() === ""}
              onClick={() => onDecide({ decision: "teach", text })}
            >
              送出
            </Button>
          </div>
        ) : null}
        <div className="loop-actions">
          {teaching ? null : (
            <Button size="sm" onClick={() => setTeaching(true)}>
              我來教你
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onDecide({ decision: "stop" })}
          >
            停止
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
  return (
    <section className="loop-card" aria-label="被中斷">
      <RotateCcw size={18} />
      <div className="loop-body">
        <b>這一輪被中斷了</b>
        <p>伺服器重新啟動，做到一半停住了。做完的步驟不會再做一次。</p>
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
              繼續
            </Button>
          </div>
        ) : null}
      </div>
    </section>
  );
}

/** The card a turn waits at: an approval, the step limit, or being stuck. */
export function TurnCard(props: {
  card: LoopCard;
  turnId: number | null;
  botName: string;
  onDecide: (d: Decision) => void;
}) {
  const { card, onDecide } = props;
  if (card.kind === "approve")
    return (
      <ApprovalCard card={card} turnId={props.turnId} botName={props.botName} />
    );
  if (card.kind === "limit")
    return <LimitCard card={card} onDecide={onDecide} />;
  return <StuckCard card={card} onDecide={onDecide} />;
}
