import { Archive, ArrowLeft, Plus, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Bot } from "../../lib/api";
import { go } from "../../lib/router";
import { ThreadItem } from "./ThreadItem";
import { titleOf } from "./threadState";
import { startThread, useThreadActions } from "./useThreadActions";
import { useThreads } from "./useThreads";
import "./threads.css";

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
  const [archived, setArchived] = useState(false);
  const live = useThreads(bot.id, false);
  const gone = useThreads(bot.id, true);
  const view = archived ? gone : live;
  const [q, setQ] = useState("");
  const [active, setActive] = useState(-1);
  const list = useRef<HTMLUListElement>(null);
  const t = useThreadActions(bot.id, current, async () => {
    await Promise.all([live.refresh(), gone.refresh()]);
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
    void t.attempt(async () => {
      await startThread(bot.id);
      close();
    });
  const key = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown")
      setActive((a) => Math.min(a + 1, shown.length - 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(a - 1, 0));
    else if (e.key === "Enter" && !archived) {
      const row = shown[Math.max(active, 0)];
      if (!row) return;
      close();
      go(`#/chat/${bot.id}/${row.id}`);
    } else return;
    e.preventDefault();
  };
  const count = `${gone.threads.length}${gone.hasMore ? "+" : ""}`;
  return (
    <div className="ts-panel">
      <label className="ts-search">
        <Search size={15} />
        <input
          aria-label={archived ? "找已封存的對話" : "找這個 Bot 的對話"}
          placeholder={archived ? "找已封存的對話" : "找這個 Bot 的對話"}
          ref={(el) => el?.focus({ preventScroll: true })}
          value={q}
          onChange={(e) => {
            setQ(e.target.value);
            setActive(-1);
          }}
          onKeyDown={key}
        />
      </label>
      <section className="threads" aria-label={archived ? "已封存" : "對話"}>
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
              actions={t.actions}
              href={`#/chat/${bot.id}/${x.id}`}
              go={close}
            />
          ))}
          {shown.length === 0 && view.threads.length > 0 ? (
            <li className="sub ts-none">沒有符合的對話</li>
          ) : null}
          {archived && view.threads.length === 0 ? (
            <li className="sub ts-none">沒有封存的對話</li>
          ) : null}
        </ul>
      </section>
      {view.error || t.problem ? (
        <p className="error ts-error">{t.problem || view.error}</p>
      ) : null}
      <div className="ts-sep" />
      {archived ? (
        <button
          type="button"
          className="ts-item"
          onClick={() => {
            setArchived(false);
            setActive(-1);
          }}
        >
          <ArrowLeft size={16} />
          返回對話
        </button>
      ) : (
        <>
          <button type="button" className="ts-item" onClick={create}>
            <Plus size={16} />
            新對話
            <kbd>{NEW_HINT}</kbd>
          </button>
          <button
            type="button"
            className="ts-item"
            onClick={() => {
              setArchived(true);
              setActive(-1);
            }}
          >
            <Archive size={16} />
            已封存（{count}）
          </button>
        </>
      )}
      {t.confirm ? (
        <div className="overlay">
          <div className="dialog" role="dialog" aria-label="刪除對話">
            <h2>刪除「{titleOf(t.confirm)}」？</h2>
            <p className="sub">刪除後就看不到、搜尋不到這個對話了。</p>
            <div className="actions">
              <button
                type="button"
                className="btn"
                onClick={() => t.setConfirm(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={t.removeConfirmed}
              >
                刪除
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
