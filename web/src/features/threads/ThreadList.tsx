import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type Bot, type ChatThread } from "../../lib/api";
import { go } from "../../lib/router";
import { ThreadItem } from "./ThreadItem";
import { titleOf } from "./threadState";
import { useThreads } from "./useThreads";
import "./threads.css";

/** The selected Bot's conversations under the Bot grid. */
export function ThreadList({
  bot,
  current,
  close,
}: {
  bot: Bot | undefined;
  current?: number;
  close: () => void;
}) {
  const [archived, setArchived] = useState(false);
  const { threads, hasMore, more, refresh, error } = useThreads(
    bot?.id,
    archived,
  );
  const [confirm, setConfirm] = useState<ChatThread | null>(null);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    if (current !== undefined) void refresh();
  }, [current, refresh]);

  if (!bot) return null;
  const botId = bot.id;
  const leave = (t: ChatThread) => {
    if (t.id === current) go(`#/chat/${botId}`);
  };
  const attempt = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      await refresh();
    } catch (e) {
      setProblem(e instanceof Error ? e.message : "沒有成功");
    }
  };
  const actions = {
    rename: (t: ChatThread, title: string) =>
      void attempt(() => api.updateThread(t.id, { title })),
    archive: (t: ChatThread) =>
      void attempt(async () => {
        await api.updateThread(t.id, { archived: true });
        leave(t);
      }),
    restore: (t: ChatThread) =>
      void attempt(() => api.updateThread(t.id, { archived: false })),
    remove: setConfirm,
  };
  const create = () =>
    void attempt(async () => {
      const t = await api.createThread(botId);
      close();
      go(`#/chat/${botId}/${t.id}`);
    });
  return (
    <section className="threads" aria-label="對話">
      <h3 className="threads-head">{archived ? "已封存" : "對話"}</h3>
      <ul
        className="thread-list"
        onScroll={(e) => {
          const el = e.currentTarget;
          if (el.scrollHeight - el.scrollTop - el.clientHeight < 80)
            void more();
        }}
      >
        {threads.map((t) => (
          <ThreadItem
            key={t.id}
            t={t}
            current={t.id === current}
            archived={archived}
            actions={actions}
            href={`#/chat/${botId}/${t.id}`}
            go={close}
          />
        ))}
        {hasMore ? (
          <li>
            <button type="button" className="thread-more-btn" onClick={more}>
              更多
            </button>
          </li>
        ) : null}
      </ul>
      {error || problem ? <p className="error">{problem || error}</p> : null}
      {archived ? (
        <button
          type="button"
          className="thread-foot"
          onClick={() => setArchived(false)}
        >
          返回對話
        </button>
      ) : (
        <>
          <button type="button" className="thread-new" onClick={create}>
            <Plus size={16} />
            新對話
          </button>
          <button
            type="button"
            className="thread-foot"
            onClick={() => setArchived(true)}
          >
            已封存
          </button>
        </>
      )}
      {confirm ? (
        <div className="overlay">
          <div className="dialog" role="dialog" aria-label="刪除對話">
            <h2>刪除「{titleOf(confirm)}」？</h2>
            <p className="sub">刪除後就看不到、搜尋不到這個對話了。</p>
            <div className="actions">
              <button
                type="button"
                className="btn"
                onClick={() => setConfirm(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={() => {
                  const t = confirm;
                  setConfirm(null);
                  void attempt(async () => {
                    await api.deleteThread(t.id);
                    leave(t);
                  });
                }}
              >
                刪除
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </section>
  );
}
