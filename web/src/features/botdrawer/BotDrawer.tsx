import { ArrowUpRight, Check, SlidersHorizontal, Wand2, X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { api, type Bot, type BotDetail } from "../../lib/api";
import { ToolToggles } from "../../ui/AbilityCards";
import { useBotSettings } from "../../ui/botSettings";
import { ModeLine } from "../../ui/ModeLine";
import { ModelCard } from "../../ui/ModelCard";
import { saving } from "../../ui/toastStore";
import { useFocusTrap } from "../../ui/useFocusTrap";
import { closeBotDrawer, openBotDrawer, useBotDrawerOpen } from "./drawerStore";
import "./botdrawer.css";

const SAVE_AFTER_MS = 800;

/** 指示: saved a moment after typing stops, when it loses focus, and when the panel closes. */
function Instructions({ bot }: { bot: BotDetail }) {
  const [text, setText] = useState(bot.instructions);
  const saved = useRef(bot.instructions);
  const latest = useRef(text);
  const timer = useRef<number>(0);
  const flush = useRef(() => {});
  flush.current = () => {
    window.clearTimeout(timer.current);
    if (latest.current === saved.current) return;
    saved.current = latest.current;
    void saving(
      () => api.updateBot(bot.id, { instructions: latest.current }),
      "指示",
    );
  };
  useEffect(() => () => flush.current(), []);
  return (
    <textarea
      className="drawer-text"
      aria-label="指示"
      value={text}
      rows={4}
      onChange={(e) => {
        latest.current = e.target.value;
        setText(e.target.value);
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => flush.current(), SAVE_AFTER_MS);
      }}
      onBlur={() => flush.current()}
    />
  );
}

function Abilities({ id }: { id: number }) {
  const { settings, error, set } = useBotSettings(String(id));
  return (
    <>
      {settings && <ToolToggles settings={settings} set={set} />}
      {settings && (
        <ModeLine id={id} settings={settings} onLeave={closeBotDrawer} />
      )}
      {error && <p className="msg bad">{error}</p>}
    </>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="drawer-sec">
      <h3>{title}</h3>
      {children}
    </section>
  );
}

function Panel({
  bot,
  faceEditor,
}: {
  bot: Bot;
  faceEditor: (bot: Bot, close: () => void) => ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [detail, setDetail] = useState<BotDetail | null>(null);
  const [face, setFace] = useState(false);
  useFocusTrap(box, !face);
  // another Bot's chat (a new Panel) starts with the panel shut
  useEffect(() => closeBotDrawer, []);
  useEffect(() => {
    api
      .bot(bot.id)
      .then(setDetail)
      .catch(() => {});
  }, [bot.id]);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // a dialog or an open list on top takes the key first
      if (document.querySelector(".overlay, [role=listbox]")) return;
      closeBotDrawer();
    };
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, []);
  const group = bot.kind === "group";
  return (
    <>
      <button
        type="button"
        className="drawer-scrim"
        aria-label="關閉 Bot 設定"
        tabIndex={-1}
        onClick={closeBotDrawer}
      />
      <aside
        className="drawer"
        role="dialog"
        aria-modal="true"
        aria-label="Bot 設定"
        ref={box}
      >
        <header className="drawer-head">
          <BotFace face={bot.face} scale={2.5} title={bot.name} />
          <div className="drawer-who">
            <b>{bot.name}</b>
            {group ? null : (
              <button
                type="button"
                className="link-btn"
                onClick={() => setFace(true)}
              >
                <Wand2 size={14} />
                捏臉
              </button>
            )}
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="關閉"
            onClick={closeBotDrawer}
          >
            <X size={18} />
          </button>
        </header>
        <div className="drawer-body">
          {group ? (
            <p className="sub">群組聊天的成員和名字在「完整設定」改。</p>
          ) : detail ? (
            <>
              <Section title="指示">
                <Instructions bot={detail} />
              </Section>
              <Section title="模型">
                <ModelCard id={bot.id} initial={detail.models} drawer />
              </Section>
              <Section title="能做什麼">
                <Abilities id={bot.id} />
              </Section>
            </>
          ) : null}
        </div>
        <footer className="drawer-foot">
          <span className="sub">
            <Check size={14} />
            改了就存
          </span>
          <a
            className="btn sm"
            href={`#/manage/bot/${bot.id}`}
            onClick={closeBotDrawer}
          >
            完整設定
            <ArrowUpRight size={14} />
          </a>
        </footer>
      </aside>
      {face ? faceEditor(bot, () => setFace(false)) : null}
    </>
  );
}

/** The Bot settings slide-out over the chat (a full-screen sheet on a phone). */
export function BotDrawer({
  bot,
  faceEditor,
}: {
  bot: Bot;
  faceEditor: (bot: Bot, close: () => void) => ReactNode;
}) {
  const open = useBotDrawerOpen();
  return open ? <Panel key={bot.id} bot={bot} faceEditor={faceEditor} /> : null;
}

/** The ⚙ at the right of the chat header. */
export function BotDrawerButton() {
  const open = useBotDrawerOpen();
  return (
    <button
      type="button"
      className="icon-btn"
      aria-label="Bot 設定"
      aria-expanded={open}
      onClick={openBotDrawer}
    >
      <SlidersHorizontal size={18} />
    </button>
  );
}
