import { CodeXml } from "lucide-react";
import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { api } from "../../lib/api";
import { projectName } from "../../lib/api/projects";
import { onServerEvent } from "../../lib/eventStream";
import { ChangesButton } from "./changes/ChangesButton";
import "./chatTitle.css";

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
  const [project, setProject] = useState<string | null>(null);
  useEffect(() => {
    setTitle("");
    setProject(null);
    if (threadId === undefined) return;
    let here = true;
    const load = () =>
      api
        .threadById(threadId)
        .then((t) => {
          if (!here) return;
          setTitle(t.title);
          setProject(t.project);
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
      {project ? (
        <a
          className="chat-project"
          href="#/code"
          title={t("code.openAll", { dir: project })}
          aria-label={t("code.openAll", { dir: project })}
        >
          <CodeXml size={16} aria-hidden="true" />
          <span>{projectName(project)}</span>
        </a>
      ) : null}
      {project && threadId !== undefined ? (
        <ChangesButton threadId={threadId} />
      ) : null}
      <span className="grow" />
      {menu}
    </>
  );
}
