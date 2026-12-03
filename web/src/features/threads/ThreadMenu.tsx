import { MoreHorizontal } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api, type ChatThread } from "../../lib/api";
import { openBrowserLive } from "../../lib/browserLiveStore";
import { onServerEvent } from "../../lib/eventStream";
import { go } from "../../lib/router";
import { openThreadFiles } from "../../lib/threadFilesStore";
import { ThreadPop } from "./ThreadItem";
import { titleOf } from "./threadState";
import "./threads.css";

type Asking = "rename" | "delete" | null;

/** The "..." menu in the chat header: the same actions as the conversation list. */
export function ThreadMenu({ threadId }: { threadId: number }) {
  const t = useT();
  const [th, setTh] = useState<ChatThread | null>(null);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const [draft, setDraft] = useState("");
  const [problem, setProblem] = useState("");

  const load = useCallback(() => {
    api
      .threadById(threadId)
      .then(setTh)
      .catch(() => {});
  }, [threadId]);
  useEffect(() => {
    load();
    return onServerEvent((ev) => {
      if (ev.thread_id === threadId && ev.kind.startsWith("thread.")) load();
    });
  }, [threadId, load]);

  if (!th) return null;
  const leave = () => go(`#/chat/${th.bot_id}`);
  const attempt = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      setAsking(null);
    } catch (e) {
      setProblem(e instanceof Error ? e.message : t("threads.failed"));
    }
  };
  const actions = {
    rename: () => {
      setDraft(th.title_custom ?? th.title);
      setAsking("rename");
    },
    archive: () =>
      void attempt(async () => {
        await api.updateThread(th.id, { archived: true });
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
        aria-label={t("threads.item.options")}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <MoreHorizontal size={18} />
      </button>
      {open ? (
        <ThreadPop
          t={th}
          anchor={wrap}
          actions={actions}
          edit={actions.rename}
          files={openThreadFiles}
          browser={openBrowserLive}
          close={() => setOpen(false)}
        />
      ) : null}
      {asking ? (
        <div className="overlay">
          <div
            className="dialog"
            role="dialog"
            aria-label={t("threads.menu.chat")}
          >
            {asking === "rename" ? (
              <>
                <h2>{t("threads.menu.rename")}</h2>
                <input
                  className="dialog-input"
                  aria-label={t("threads.item.name")}
                  value={draft}
                  maxLength={40}
                  ref={(el) => el?.focus()}
                  onChange={(e) => setDraft(e.target.value)}
                />
              </>
            ) : (
              <>
                <h2>{t("threads.delete.title", { title: titleOf(th) })}</h2>
                <p className="sub">{t("threads.delete.body")}</p>
              </>
            )}
            {problem ? <p className="error">{problem}</p> : null}
            <div className="actions">
              <button
                type="button"
                className="btn"
                onClick={() => setAsking(null)}
              >
                {t("threads.cancel")}
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={() =>
                  void attempt(async () => {
                    if (asking === "rename") {
                      await api.updateThread(th.id, { title: draft });
                    } else {
                      await api.deleteThread(th.id);
                      leave();
                    }
                  })
                }
              >
                {asking === "rename"
                  ? t("threads.menu.ok")
                  : t("threads.deleteBtn")}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
