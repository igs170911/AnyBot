import { MoreHorizontal } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api, type ChatThread } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { isEnter } from "../../lib/ime";
import { openLive } from "../../lib/liveStore";
import { go } from "../../lib/router";
import { openThreadFiles } from "../../lib/threadFilesStore";
import { Dialog } from "../../ui/Dialog";
import { IconButton } from "../../ui/IconButton";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";
import { ThreadPop } from "./ThreadItem";
import { titleOf } from "./threadState";
import "./threads.css";

type Asking = "rename" | "delete" | null;

/** The "..." menu in the chat header: the same actions as the conversation list. */
export function ThreadMenu({ threadId }: { threadId: number }) {
  // each conversation has its own menu: nothing of the one before stays in it
  return <MenuOf key={threadId} threadId={threadId} />;
}

function MenuOf({ threadId }: { threadId: number }) {
  const t = useT();
  const [th, setTh] = useState<ChatThread | null>(null);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const [draft, setDraft] = useState("");
  const [problem, setProblem] = useState("");

  const [failed, setFailed] = useState(false);
  const here = useRef(true);

  const load = useCallback(async () => {
    try {
      setTh(await api.threadById(threadId));
      setFailed(false);
      return true;
    } catch {
      setFailed(true);
      return false;
    }
  }, [threadId]);
  useEffect(() => {
    here.current = true;
    void load();
    const off = onServerEvent((ev) => {
      if (ev.thread_id === threadId && ev.kind.startsWith("thread."))
        void load();
    });
    return () => {
      here.current = false;
      off();
    };
  }, [threadId, load]);

  const loadAndOpen = async () => {
    if (await load()) setOpen(true);
    else toast.problem(t("threads.loadFailed"), () => void loadAndOpen());
  };
  if (!th)
    return failed ? (
      <IconButton
        onClick={() => void loadAndOpen()}
        icon={MoreHorizontal}
        label={t("threads.item.options")}
      />
    ) : null;
  const leave = () => {
    // the person may have gone to another conversation while this was sent
    if (here.current) go(`#/chat/${th.bot_id}`);
  };
  const attempt = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      setAsking(null);
    } catch (e) {
      setProblem(e instanceof Error ? e.message : t("threads.failed"));
    }
  };
  const submit = () =>
    void attempt(async () => {
      if (asking === "rename") {
        await api.updateThread(th.id, { title: draft });
      } else {
        await api.deleteThread(th.id);
        leave();
      }
    });
  const archive = async () => {
    try {
      await api.updateThread(th.id, { archived: true });
      leave();
    } catch (e) {
      toast.failed(reasonOf(e), () => void archive());
    }
  };
  const actions = {
    rename: () => {
      setDraft(th.title_custom ?? th.title);
      setAsking("rename");
    },
    archive,
    restore: () => {},
    remove: () => setAsking("delete"),
  };
  return (
    <div className="thread-menu" ref={wrap}>
      <IconButton
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        icon={MoreHorizontal}
        label={t("threads.item.options")}
      />
      {open ? (
        <ThreadPop
          t={th}
          anchor={wrap}
          actions={actions}
          edit={actions.rename}
          files={openThreadFiles}
          live={openLive}
          close={() => setOpen(false)}
        />
      ) : null}
      {asking ? (
        <Dialog
          title={
            asking === "rename"
              ? t("threads.menu.rename")
              : t("threads.delete.title", { title: titleOf(th) })
          }
          label={t("threads.menu.chat")}
          onClose={() => setAsking(null)}
          confirm={{
            label:
              asking === "rename"
                ? t("threads.menu.ok")
                : t("threads.deleteBtn"),
            variant: asking === "rename" ? "primary" : "danger",
            onClick: submit,
          }}
        >
          {asking === "rename" ? (
            <TextField
              aria-label={t("threads.item.name")}
              value={draft}
              maxLength={40}
              ref={(el) => el?.focus()}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (isEnter(e)) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
          ) : (
            <p className="sub">{t("threads.delete.body")}</p>
          )}
          {problem ? <p className="error">{problem}</p> : null}
        </Dialog>
      ) : null}
    </div>
  );
}
