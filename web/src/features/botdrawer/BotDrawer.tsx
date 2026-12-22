import { ArrowUpRight, Check, SlidersHorizontal, Wand2, X } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { BotFace } from "../../avatar/BotFace";
import { t, useT } from "../../i18n";
import { api, type Bot, type BotDetail } from "../../lib/api";
import { isEscape } from "../../lib/ime";
import { ToolToggles } from "../../ui/AbilityCards";
import { useBotSettings } from "../../ui/botSettings";
import { ErrorNote } from "../../ui/ErrorNote";
import { ModeLine } from "../../ui/ModeLine";
import { ModelCard } from "../../ui/ModelCard";
import { saving } from "../../ui/toastStore";
import { useFocusTrap } from "../../ui/useFocusTrap";
import { closeBotDrawer, openBotDrawer, useBotDrawerOpen } from "./drawerStore";
import "./botdrawer.css";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { Skeleton } from "../../ui/Skeleton";
import { Splitter, useSideSplit } from "../../ui/Splitter";
import { TextArea } from "../../ui/TextArea";

const SAVE_AFTER_MS = 800;

/** 指示: saved a moment after typing stops, when it loses focus, and when the panel closes. */
function Instructions({ bot }: { bot: BotDetail }) {
  useT();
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
      t("bots.instructions"),
    );
  };
  useEffect(() => () => flush.current(), []);
  return (
    <TextArea
      className="drawer-text"
      aria-label={t("bots.instructions")}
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
  const { settings, error, set, reload } = useBotSettings(String(id));
  return (
    <>
      {settings && <ToolToggles settings={settings} set={set} />}
      {settings && (
        <ModeLine id={id} settings={settings} onLeave={closeBotDrawer} />
      )}
      {error ? <ErrorNote text={error} retry={reload} /> : null}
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
  useT();
  const split = useSideSplit("drawer");
  const box = useRef<HTMLDivElement>(null);
  const [detail, setDetail] = useState<BotDetail | null>(null);
  const [failed, setFailed] = useState(false);
  const [face, setFace] = useState(false);
  useFocusTrap(box, !face);
  // another Bot's chat (a new Panel) starts with the panel shut
  useEffect(() => closeBotDrawer, []);
  const loadDetail = useCallback(() => {
    setFailed(false);
    api
      .bot(bot.id)
      .then((d) => {
        setDetail(d);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [bot.id]);
  useEffect(loadDetail, [loadDetail]);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (!isEscape(e)) return;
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
      <RowButton
        className="drawer-scrim"
        aria-label={t("bots.drawer.closeScrim")}
        tabIndex={-1}
        onClick={closeBotDrawer}
      />
      <aside
        className="drawer"
        role="dialog"
        aria-modal="true"
        aria-label={t("bots.drawer.title")}
        ref={box}
      >
        <header className="drawer-head">
          <BotFace face={bot.face} scale={2.5} title={bot.name} />
          <div className="drawer-who">
            <b>{bot.name}</b>
            {group ? null : (
              <RowButton className="link-btn" onClick={() => setFace(true)}>
                <Wand2 size={14} />
                {t("bots.face")}
              </RowButton>
            )}
          </div>
          <IconButton
            onClick={closeBotDrawer}
            icon={X}
            label={t("bots.drawer.close")}
          />
        </header>
        <div className="drawer-body">
          {group ? (
            <p className="sub">{t("bots.drawer.groupNote")}</p>
          ) : failed && !detail ? (
            <ErrorNote text={t("bots.loadFailed")} retry={loadDetail} />
          ) : detail ? (
            <>
              <Section title={t("bots.instructions")}>
                <Instructions bot={detail} />
              </Section>
              <Section title={t("bots.drawer.model")}>
                <ModelCard id={bot.id} initial={detail.models} drawer />
              </Section>
              <Section title={t("bots.drawer.abilities")}>
                <Abilities id={bot.id} />
              </Section>
            </>
          ) : (
            <Skeleton rows={3} />
          )}
        </div>
        <footer className="drawer-foot">
          <span className="sub">
            <Check size={14} />
            {t("bots.drawer.autosave")}
          </span>
          <a
            className="btn sm"
            href={`#/manage/bot/${bot.id}`}
            onClick={closeBotDrawer}
          >
            {t("bots.drawer.full")}
            <ArrowUpRight size={14} />
          </a>
        </footer>
        {/* last, so the focus that moves in lands on the drawer's own first control */}
        {split ? <Splitter {...split} /> : null}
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
  useT();
  const open = useBotDrawerOpen();
  return (
    <IconButton
      aria-expanded={open}
      onClick={openBotDrawer}
      icon={SlidersHorizontal}
      label={t("bots.drawer.title")}
    />
  );
}
