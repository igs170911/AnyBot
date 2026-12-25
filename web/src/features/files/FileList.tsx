import { Files } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type FileInfo, fileUrl } from "../../lib/activityApi";
import { rangeOf } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { useInfinite } from "../../lib/useInfinite";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { Skeleton } from "../../ui/Skeleton";
import { FileFilters, type FileLayout, NO_FILE_FILTER } from "./FileFilters";
import { FileItem } from "./FileItem";

/** Every file a Bot gave you or you gave a Bot, newest first, loading as you scroll. */
export function FileList({ bots }: { bots: Bot[] }) {
  const t = useT();
  const [filter, setFilter] = useState(NO_FILE_FILTER);
  const [layout, setLayout] = useState<FileLayout>("grid");
  const [open, setOpen] = useState<FileInfo | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const key = JSON.stringify(filter);
  const list = useInfinite<FileInfo, number>(key, async (after) => {
    const r = filter.range === "all" ? null : rangeOf(filter.range, Date.now());
    const page = await activityApi.files({
      kind: filter.kind,
      bot: filter.bot ?? undefined,
      from: r?.from,
      q: filter.q.trim() || undefined,
      after,
    });
    setNow(Date.now());
    return { items: page.files, next: page.next };
  });
  const reload = useRef(list.reload);
  reload.current = list.reload;
  useEffect(
    () =>
      onServerEvent((e) => {
        if (
          e.kind === "file.viewed" ||
          e.kind === "chat.user" ||
          e.kind === "tool.finished"
        )
          reload.current();
      }),
    [],
  );
  const byId = useMemo(() => new Map(bots.map((b) => [b.id, b])), [bots]);
  // no file yet: there is nothing to narrow down
  const bare =
    list.done &&
    list.items.length === 0 &&
    key === JSON.stringify(NO_FILE_FILTER);
  return (
    <>
      {bare ? null : (
        <FileFilters
          bots={bots}
          value={filter}
          onChange={setFilter}
          layout={layout}
          onLayout={setLayout}
        />
      )}
      {list.items.length === 0 && list.done ? (
        <EmptyState
          icon={Files}
          text={bare ? t("outputs.empty") : t("outputs.emptyFiltered")}
        />
      ) : (
        <ul
          className="fi-list"
          data-layout={layout}
          aria-label={t("outputs.title")}
        >
          {list.items.map((f) => (
            <FileItem
              key={f.id}
              file={f}
              bot={byId.get(f.bot_id)}
              layout={layout}
              now={now}
              onOpen={() => setOpen(f)}
            />
          ))}
        </ul>
      )}
      {list.failed ? (
        <ErrorNote text={t("tasks.loadFailed")} retry={list.reload} />
      ) : null}
      {list.loading ? <Skeleton rows={2} /> : null}
      <div className="pg-end" ref={list.sentinel} />
      {open ? (
        <FilePreview
          file={{
            name: open.name,
            mime: open.mime,
            kind: open.kind,
            bytes: open.bytes,
            sha12: open.sha12,
            viewUrl: fileUrl(open.id, "view"),
            downloadUrl: fileUrl(open.id, "download"),
          }}
          onClose={() => setOpen(null)}
        />
      ) : null}
    </>
  );
}
