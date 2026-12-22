import { Files, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type FileInfo, fileUrl } from "../../lib/activityApi";
import type { Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { isEscape } from "../../lib/ime";
import { go } from "../../lib/router";
import {
  closeThreadFiles,
  useThreadFilesOpen,
} from "../../lib/threadFilesStore";
import { useInfinite } from "../../lib/useInfinite";
import { Button } from "../../ui/Button";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { useFocusTrap } from "../../ui/useFocusTrap";
import { FileItem } from "./FileItem";
import "./files.css";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { Skeleton } from "../../ui/Skeleton";
import { Splitter, useSideSplit } from "../../ui/Splitter";

function Panel({ bot, threadId }: { bot: Bot; threadId: number }) {
  const t = useT();
  const split = useSideSplit("drawer");
  const box = useRef<HTMLDivElement>(null);
  const [shown, setShown] = useState<FileInfo | null>(null);
  const [now, setNow] = useState(() => Date.now());
  useFocusTrap(box, shown === null);
  const list = useInfinite<FileInfo, number>(
    String(threadId),
    async (after) => {
      const page = await activityApi.files({ thread: threadId, after });
      setNow(Date.now());
      return { items: page.files, next: page.next };
    },
  );
  const reload = useRef(list.reload);
  reload.current = list.reload;
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.thread_id === threadId && e.kind === "tool.finished")
          reload.current();
        if (e.kind === "file.viewed") reload.current();
      }),
    [threadId],
  );
  // another conversation (a new Panel) starts with the drawer shut
  useEffect(() => closeThreadFiles, []);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (!isEscape(e)) return;
      if (document.querySelector(".overlay, [role=listbox]")) return;
      closeThreadFiles();
    };
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, []);
  return (
    <>
      <RowButton
        className="drawer-scrim"
        aria-label={t("common.close")}
        tabIndex={-1}
        onClick={closeThreadFiles}
      />
      <aside
        className="drawer"
        role="dialog"
        aria-modal="true"
        aria-label={t("threads.item.files")}
        ref={box}
      >
        <header className="drawer-head">
          <div className="drawer-who">
            <b>{t("threads.item.files")}</b>
          </div>
          <IconButton
            onClick={closeThreadFiles}
            icon={X}
            label={t("common.close")}
          />
        </header>
        <div className="drawer-body">
          {list.items.length === 0 && list.done ? (
            <EmptyState icon={Files} text={t("outputs.thread.empty")} />
          ) : (
            <ul
              className="fi-list"
              data-layout="list"
              aria-label={t("threads.item.files")}
            >
              {list.items.map((f) => (
                <FileItem
                  key={f.id}
                  file={f}
                  bot={bot}
                  layout="list"
                  now={now}
                  onOpen={() => setShown(f)}
                />
              ))}
            </ul>
          )}
          {list.failed ? (
            <ErrorNote text={t("tasks.loadFailed")} retry={list.reload} />
          ) : null}
          {list.loading ? <Skeleton rows={2} /> : null}
          <div className="pg-end" ref={list.sentinel} />
        </div>
        <footer className="drawer-foot">
          <Button
            size="sm"
            onClick={() => {
              closeThreadFiles();
              go("#/outputs");
            }}
          >
            {t("outputs.thread.all")}
          </Button>
        </footer>
        {/* last, so the focus that moves in lands on the drawer's own first control */}
        {split ? <Splitter {...split} /> : null}
      </aside>
      {shown ? (
        <FilePreview
          file={{
            name: shown.name,
            mime: shown.mime,
            kind: shown.kind,
            bytes: shown.bytes,
            sha12: shown.sha12,
            viewUrl: fileUrl(shown.id, "view"),
            downloadUrl: fileUrl(shown.id, "download"),
          }}
          onClose={() => setShown(null)}
        />
      ) : null}
    </>
  );
}

/** The slide-out of this conversation's files, opened from the chat header's ⋯ menu. */
export function ThreadFilesDrawer({
  bot,
  threadId,
}: {
  bot: Bot;
  threadId: number;
}) {
  const open = useThreadFilesOpen();
  return open ? <Panel key={threadId} bot={bot} threadId={threadId} /> : null;
}
