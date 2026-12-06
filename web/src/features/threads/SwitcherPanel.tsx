import {
  Archive,
  ArrowLeft,
  CalendarClock,
  Plus,
  Settings,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { go } from "../../lib/router";
import { ThreadItem } from "./ThreadItem";
import { titleOf } from "./threadState";
import { startThread, useThreadActions } from "./useThreadActions";
import { useThreads } from "./useThreads";
import "./threads.css";
import { composing, isEnter } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";

/** The shortcut shown beside 「新對話」: ⌘N on a Mac, Ctrl N elsewhere. */
export const NEW_HINT = /Mac|iPhone|iPad/.test(navigator.platform)
  ? "⌘N"
  : "Ctrl N";

/**
 * What the title button opens: this Bot's conversations (search, rows with
 * their ⋯ menu, 新對話, 已封存). Arrow keys move, Enter opens, Esc is the
 * caller's.
 */
export function SwitcherPanel({
  bot,
  current,
  close,
}: {
  bot: Bot;
  current?: number;
  close: () => void;
}) {
  const t = useT();
  // 已封存 or 排程的對話 instead of the Bot's other threads
  const [aside, setAside] = useState<"archived" | "scheduled" | null>(null);
  const archived = aside === "archived";
  const live = useThreads(bot.id, false, false);
  const gone = useThreads(bot.id, true);
  const timed = useThreads(bot.id, false, true);
  const view =
    aside === "archived" ? gone : aside === "scheduled" ? timed : live;
  const [q, setQ] = useState("");
  const [active, setActive] = useState(-1);
  const list = useRef<HTMLUListElement>(null);
  const acts = useThreadActions(bot.id, current, async () => {
    await Promise.all([live.refresh(), gone.refresh(), timed.refresh()]);
  });
  const needle = q.trim().toLowerCase();
  const shown = useMemo(
    () => view.threads.filter((x) => titleOf(x).toLowerCase().includes(needle)),
    [view.threads, needle],
  );
  // a search looks through every page, not only the loaded ones
  const { hasMore, more } = view;
  useEffect(() => {
    if (needle && hasMore) void more();
  }, [needle, hasMore, more]);
  useEffect(() => {
    list.current
      ?.querySelectorAll("li.thread-row")
      [active]?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const create = () =>
    void acts.attempt(async () => {
      await startThread(bot.id);
      close();
    });
  const key = (e: React.KeyboardEvent) => {
    if (composing(e)) return;
    if (e.key === "ArrowDown")
      setActive((a) => Math.min(a + 1, shown.length - 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(a - 1, 0));
    else if (isEnter(e) && !archived) {
      const row = shown[Math.max(active, 0)];
      if (!row) return;
      close();
      go(`#/chat/${bot.id}/${row.id}`);
    } else return;
    e.preventDefault();
  };
  const count = `${gone.threads.length}${gone.hasMore ? "+" : ""}`;
  const timedCount = `${timed.threads.length}${timed.hasMore ? "+" : ""}`;
  const show = (a: typeof aside) => {
    setAside(a);
    setActive(-1);
  };
  return (
    <div className="ts-panel">
      <SearchField
        label={
          archived
            ? t("threads.panel.findArchived")
            : t("threads.panel.findBot")
        }
        ref={(el) => el?.focus({ preventScroll: true })}
        value={q}
        onChange={(v) => {
          setQ(v);
          setActive(-1);
        }}
        onKeyDown={key}
      />
      <section
        className="threads"
        aria-label={
          archived
            ? t("threads.panel.archived")
            : aside === "scheduled"
              ? t("threads.panel.scheduled")
              : t("threads.panel.chats")
        }
      >
        <ul
          className="thread-list ts-list"
          ref={list}
          onScroll={(e) => {
            const el = e.currentTarget;
            if (el.scrollHeight - el.scrollTop - el.clientHeight < 80)
              void view.more();
          }}
        >
          {shown.map((x, i) => (
            <ThreadItem
              key={x.id}
              t={x}
              current={x.id === current}
              kb={i === active}
              archived={archived}
              actions={acts.actions}
              href={`#/chat/${bot.id}/${x.id}`}
              go={close}
            />
          ))}
          {shown.length === 0 && view.threads.length > 0 ? (
            <li className="sub ts-none">{t("threads.panel.noMatch")}</li>
          ) : null}
          {archived && view.threads.length === 0 ? (
            <li className="sub ts-none">{t("threads.panel.noArchived")}</li>
          ) : null}
        </ul>
      </section>
      {view.error || acts.problem ? (
        <p className="error ts-error">{acts.problem || view.error}</p>
      ) : null}
      <div className="ts-sep" />
      {aside !== null ? (
        <RowButton className="ts-item" onClick={() => show(null)}>
          <ArrowLeft size={16} />
          {t("threads.panel.back")}
        </RowButton>
      ) : (
        <>
          <RowButton className="ts-item" onClick={create}>
            <Plus size={16} />
            {t("threads.panel.new")}
            <kbd>{NEW_HINT}</kbd>
          </RowButton>
          {timed.threads.length > 0 ? (
            <RowButton className="ts-item" onClick={() => show("scheduled")}>
              <CalendarClock size={16} />
              {t("threads.panel.scheduledCount", { count: timedCount })}
            </RowButton>
          ) : null}
          <RowButton className="ts-item" onClick={() => show("archived")}>
            <Archive size={16} />
            {t("threads.panel.archivedCount", { count })}
          </RowButton>
        </>
      )}
      <div className="ts-sep" />
      <RowButton
        className="ts-item"
        onClick={() => {
          close();
          go(`#/manage/bot/${bot.id}`);
        }}
      >
        <Settings size={16} />
        {t("threads.panel.botSettings")}
      </RowButton>
      {acts.confirm ? (
        <div className="overlay">
          <div
            className="dialog"
            role="dialog"
            aria-label={t("threads.delete.label")}
          >
            <h2>
              {t("threads.delete.title", { title: titleOf(acts.confirm) })}
            </h2>
            <p className="sub">{t("threads.delete.body")}</p>
            <div className="actions">
              <Button onClick={() => acts.setConfirm(null)}>
                {t("threads.cancel")}
              </Button>
              <Button onClick={acts.removeConfirmed} variant="primary">
                {t("threads.deleteBtn")}
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
