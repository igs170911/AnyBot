import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { api } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";

const RENAMES = new Set(["thread.titled", "thread.renamed"]);

/** The chat header: the thread's title, and whatever `menu` the page puts at the right. */
export function ChatTitle({
  threadId,
  menu,
  switcher,
}: {
  threadId?: number;
  menu?: ReactNode;
  /** Draws the title itself (as a button that switches conversations). */
  switcher?: (title: string) => ReactNode;
}) {
  useT();
  const [title, setTitle] = useState("");
  useEffect(() => {
    setTitle("");
    if (threadId === undefined) return;
    let here = true;
    const load = () =>
      api
        .threadById(threadId)
        .then((t) => {
          if (here) setTitle(t.title);
        })
        .catch(() => {});
    void load();
    const off = onServerEvent((ev) => {
      if (ev.thread_id === threadId && RENAMES.has(ev.kind)) void load();
    });
    return () => {
      here = false;
      off();
    };
  }, [threadId]);
  return (
    <>
      {switcher ? (
        switcher(title || t("chat.msg.newChat"))
      ) : (
        <span className="title">{title || t("chat.msg.newChat")}</span>
      )}
      <span className="grow" />
      {menu}
    </>
  );
}
