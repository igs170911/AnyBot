import { MoreHorizontal } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type ChatThread } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { go } from "../../lib/router";
import { ThreadPop } from "./ThreadItem";
import { titleOf } from "./threadState";
import "./threads.css";

type Asking = "rename" | "delete" | null;

/** The "..." menu in the chat header: the same actions as the conversation list. */
export function ThreadMenu({ threadId }: { threadId: number }) {
  const [t, setT] = useState<ChatThread | null>(null);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const [draft, setDraft] = useState("");
  const [problem, setProblem] = useState("");

  const load = useCallback(() => {
    api
      .threadById(threadId)
      .then(setT)
      .catch(() => {});
  }, [threadId]);
  useEffect(() => {
    load();
    return onServerEvent((ev) => {
      if (ev.thread_id === threadId && ev.kind.startsWith("thread.")) load();
    });
  }, [threadId, load]);

  if (!t) return null;
  const leave = () => go(`#/chat/${t.bot_id}`);
  const attempt = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      setAsking(null);
    } catch (e) {
      setProblem(e instanceof Error ? e.message : "沒有成功");
    }
  };
  const actions = {
    rename: () => {
      setDraft(t.title_custom ?? t.title);
      setAsking("rename");
    },
    archive: () =>
      void attempt(async () => {
        await api.updateThread(t.id, { archived: true });
        leave();
      }),
    restore: () => {},
    remove: () => setAsking("delete"),
  };
  return (
    <div className="thread-menu" ref={wrap}>
      <button
        type="button"
        className="icon-btn"
        aria-label="對話選項"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <MoreHorizontal size={18} />
      </button>
      {open ? (
        <ThreadPop
          t={t}
          anchor={wrap}
          actions={actions}
          edit={actions.rename}
          close={() => setOpen(false)}
        />
      ) : null}
      {asking ? (
        <div className="overlay">
          <div className="dialog" role="dialog" aria-label="對話">
            {asking === "rename" ? (
              <>
                <h2>改名</h2>
                <input
                  className="dialog-input"
                  aria-label="對話名稱"
                  value={draft}
                  maxLength={40}
                  ref={(el) => el?.focus()}
                  onChange={(e) => setDraft(e.target.value)}
                />
              </>
            ) : (
              <>
                <h2>刪除「{titleOf(t)}」？</h2>
                <p className="sub">刪除後就看不到、搜尋不到這個對話了。</p>
              </>
            )}
            {problem ? <p className="error">{problem}</p> : null}
            <div className="actions">
              <button
                type="button"
                className="btn"
                onClick={() => setAsking(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={() =>
                  void attempt(async () => {
                    if (asking === "rename") {
                      await api.updateThread(t.id, { title: draft });
                    } else {
                      await api.deleteThread(t.id);
                      leave();
                    }
                  })
                }
              >
                {asking === "rename" ? "好" : "刪除"}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
