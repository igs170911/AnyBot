import { MoreHorizontal } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api, type ChatThread } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { isEnter } from "../../lib/ime";
import { openPageDrawer } from "../../lib/pageDrawerStore";
import { go } from "../../lib/router";
import { openThreadFiles } from "../../lib/threadFilesStore";
import { Dialog } from "../../ui/Dialog";
import { IconButton } from "../../ui/IconButton";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";
import { deleteThread } from "../../ui/undoDelete";
import { ThreadPop } from "./ThreadItem";
import { titleOf } from "./threadState";
import "./threads.css";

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
  const [renaming, setRenaming] = useState(false);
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
  const submit = async () => {
    setProblem("");
    try {
      await api.updateThread(th.id, { title: draft });
      setRenaming(false);
    } catch (e) {
      setProblem(e instanceof Error ? e.message : t("threads.failed"));
    }
  };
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
      setRenaming(true);
    },
    archive,
    restore: () => {},
    remove: () =>
      void deleteThread(
        { id: th.id, title: titleOf(th) },
        { gone: leave, back: () => go(`#/chat/${th.bot_id}/${th.id}`) },
      ),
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
          pages={() => openPageDrawer(th.bot_id)}
          close={() => setOpen(false)}
        />
      ) : null}
      {renaming ? (
        <Dialog
          title={t("threads.menu.rename")}
          label={t("threads.menu.chat")}
          onClose={() => setRenaming(false)}
          confirm={{
            label: t("threads.menu.ok"),
            onClick: () => void submit(),
          }}
        >
          <TextField
            aria-label={t("threads.item.name")}
            value={draft}
            maxLength={40}
            ref={(el) => el?.focus()}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (isEnter(e)) {
                e.preventDefault();
                void submit();
              }
            }}
          />
          {problem ? <p className="error">{problem}</p> : null}
        </Dialog>
      ) : null}
    </div>
  );
}
