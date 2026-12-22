import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Key, useT } from "../../i18n";
import { hasSeen, markSeen, nextTip, placeTip, type TipId } from "./tipState";
import "./tips.css";
import { RowButton } from "../../ui/RowButton";

const TEXT: Record<TipId, { title: Key; body: Key; n: number }> = {
  reply: { title: "tips.replyTitle", body: "tips.replyBody", n: 1 },
  send: { title: "tips.interjectTitle", body: "tips.interjectBody", n: 2 },
};

const ANSWER = ".msg-row:not(.user)";
/** What a tip stands beside: the whole row or box its anchor is in. */
const COLUMN = `${ANSWER}, .composer`;

function anchorOf(id: TipId): HTMLElement | null {
  if (id === "reply")
    return document.querySelector<HTMLElement>(`${ANSWER}:hover .hov`);
  // The send/stop round buttons: not the attach (ghost) or "+" (composer-plus) ones.
  const all = [
    ...document.querySelectorAll<HTMLElement>(
      ".composer button.round:not(.ghost)",
    ),
  ].filter((b) => !b.closest(".composer-plus"));
  return all[all.length - 1] ?? null;
}

/** The two small first-use tooltips (hover an answer; the send arrow). */
export function Tips() {
  const [tip, setTip] = useState<{ id: TipId; anchor: HTMLElement } | null>(
    null,
  );
  // Whether the reply tip was already dismissed before this page loaded.
  const before = useRef(hasSeen("reply"));
  const shown = useRef<TipId | null>(null);
  shown.current = tip?.id ?? null;

  useEffect(() => {
    const look = (hovered: boolean) => {
      if (shown.current) return;
      const id = nextTip(
        {
          hovered,
          hasAnswer: document.querySelector(`${ANSWER} .reply`) !== null,
          replySeenBefore: before.current,
        },
        hasSeen,
      );
      if (!id) return;
      const anchor =
        id === "reply"
          ? document.querySelector<HTMLElement>(`${ANSWER}:hover .hov`)
          : anchorOf(id);
      if (anchor) setTip({ id, anchor });
    };
    const over = (e: PointerEvent) => {
      if (e.pointerType === "touch") return;
      if ((e.target as Element | null)?.closest?.(ANSWER)) look(true);
    };
    document.addEventListener("pointerover", over);
    const timer = window.setInterval(() => look(false), 800);
    return () => {
      document.removeEventListener("pointerover", over);
      window.clearInterval(timer);
    };
  }, []);

  if (!tip) return null;
  return (
    <Tip
      id={tip.id}
      anchor={tip.anchor}
      done={() => {
        markSeen(tip.id);
        setTip(null);
      }}
      gone={() => setTip(null)}
    />
  );
}

function Tip(props: {
  id: TipId;
  anchor: HTMLElement;
  done: () => void;
  gone: () => void;
}) {
  const tr = useT();
  const { id, anchor, done, gone } = props;
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<ReturnType<typeof placeTip> | null>(null);

  useLayoutEffect(() => {
    const move = () => {
      const el = box.current;
      if (!el) return;
      if (!anchor.isConnected) return gone();
      setAt(
        placeTip(
          anchor.getBoundingClientRect(),
          { w: el.offsetWidth, h: el.offsetHeight },
          { w: window.innerWidth, h: window.innerHeight },
          anchor.closest(COLUMN)?.getBoundingClientRect() ?? null,
        ),
      );
    };
    move();
    window.addEventListener("resize", move);
    window.addEventListener("scroll", move, true);
    return () => {
      window.removeEventListener("resize", move);
      window.removeEventListener("scroll", move, true);
    };
  }, [anchor, gone]);

  // Using the thing the tip points at counts as having read it (and its popover
  // would otherwise hang under the tip).
  useEffect(() => {
    const used = (e: Event) => {
      if (anchor.contains(e.target as Node)) done();
    };
    document.addEventListener("pointerdown", used, true);
    return () => document.removeEventListener("pointerdown", used, true);
  }, [anchor, done]);

  const t = TEXT[id];
  return (
    <div
      ref={box}
      className={`tip ${at?.side ?? "below"}`}
      role="status"
      data-tip={id}
      style={
        {
          left: at?.left ?? 0,
          top: at?.top ?? 0,
          visibility: at ? "visible" : "hidden",
          "--arrow": `${at?.arrow ?? 20}px`,
        } as React.CSSProperties
      }
    >
      <b>{tr(t.title)}</b>
      <p>{tr(t.body)}</p>
      <div className="tip-foot">
        <span>{tr("tips.step", { n: t.n, total: 2 })}</span>
        <RowButton onClick={done}>{tr("common.gotIt")}</RowButton>
      </div>
    </div>
  );
}
