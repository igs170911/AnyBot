import {
  ChevronRight,
  FolderOpen,
  FolderPlus,
  Search,
  Trash2,
  Upload,
} from "lucide-react";
import {
  type DragEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import { activityApi, type DirEntry, workdirUrl } from "../../lib/activityApi";
import { ApiError, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { guessType } from "../../ui/files/mime";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";
import { Select } from "../../ui/Select";
import { Skeleton } from "../../ui/Skeleton";
import { toast } from "../../ui/toastStore";
import { WorkDirDeleteDialog } from "./WorkDirDeleteDialog";
import { WorkDirNameDialog } from "./WorkDirNameDialog";
import { WorkDirRow } from "./WorkDirRow";

const HOST = "host";

/** `a/b` plus `c` is `a/b/c`; the folder itself is the empty path. */
function join(dir: string, name: string): string {
  return dir ? `${dir}/${name}` : name;
}

/** Browse and manage a Bot's work folder: preview, download, upload, mkdir, rename, delete. */
export function WorkDirBrowser({ bots }: { bots: Bot[] }) {
  const t = useT();
  const real = bots.filter((b) => b.kind === "bot");
  const [botId, setBotId] = useState<number | null>(null);
  const bot = botId ?? real[0]?.id ?? null;
  const [path, setPath] = useState("");
  const [q, setQ] = useState("");
  const [entries, setEntries] = useState<DirEntry[] | null>(null);
  const [root, setRoot] = useState("");
  const [error, setError] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [picked, setPicked] = useState<string[]>([]);
  const [asking, setAsking] = useState<string[] | null>(null);
  const [making, setMaking] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [uploading, setUploading] = useState(false);
  const [dragging, setDragging] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  const load = useCallback(
    (live: () => boolean) => {
      if (bot === null) return;
      activityApi
        .workdir(bot, path, HOST)
        .then((r) => {
          if (!live()) return;
          setEntries(r.entries);
          setRoot(r.root);
          setError("");
          setNow(Date.now());
        })
        .catch(
          (e) =>
            live() &&
            setError(e instanceof ApiError ? e.message : t("tasks.loadFailed")),
        );
    },
    [bot, path, t],
  );
  const reload = useRef(load);
  reload.current = load;

  useEffect(() => {
    let live = true;
    setEntries(null);
    setError("");
    load(() => live);
    return () => {
      live = false;
    };
  }, [load]);

  useEffect(
    () =>
      onServerEvent((e) => {
        if (
          (e.kind === "workdir.deleted" || e.kind === "workdir.changed") &&
          e.bot_id === bot
        )
          reload.current(() => true);
      }),
    [bot],
  );

  const visible = useMemo(() => {
    if (!entries) return null;
    const needle = q.trim().toLowerCase();
    if (!needle) return entries;
    return entries.filter((e) => e.name.toLowerCase().includes(needle));
  }, [entries, q]);

  if (bot === null)
    return <EmptyState icon={FolderOpen} text={t("outputs.work.noBots")} />;

  // the selection and filter are of one folder of one Bot: never follow a move
  const go = (next: string) => {
    setPath(next);
    setQ("");
    setPicked([]);
  };

  async function uploadFiles(list: FileList | File[]) {
    if (bot === null) return;
    const files = [...list];
    if (files.length === 0) return;
    setUploading(true);
    let ok = 0;
    const failed: string[] = [];
    for (const file of files) {
      try {
        await activityApi.workdirUpload(bot, path, file, HOST);
        ok += 1;
      } catch {
        failed.push(file.name);
      }
    }
    setUploading(false);
    if (ok > 0) {
      toast.done(t("outputs.work.uploaded", { n: ok }));
      reload.current(() => true);
    }
    if (failed.length > 0)
      toast.failed(t("outputs.work.notUploaded", { names: failed.join(", ") }));
  }

  function onDragOver(e: DragEvent<HTMLElement>) {
    if (!e.dataTransfer.types.includes("Files")) return;
    e.preventDefault();
    if (!dragging) setDragging(true);
  }

  function onDragLeave(e: DragEvent<HTMLElement>) {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null))
      setDragging(false);
  }

  function onDrop(e: DragEvent<HTMLElement>) {
    e.preventDefault();
    setDragging(false);
    if (e.dataTransfer.files.length > 0) void uploadFiles(e.dataTransfer.files);
  }

  const crumbs = path ? path.split("/") : [];
  const names = visible?.map((e) => e.name) ?? [];
  const items = (entries ?? [])
    .filter((e) => (asking ?? []).includes(e.name))
    .map((e) => ({ path: join(path, e.name), name: e.name, dir: e.dir }));
  const toggle = (name: string, on: boolean) =>
    setPicked((p) => (on ? [...p, name] : p.filter((n) => n !== name)));
  const guess = open ? guessType(open) : null;
  const retry = () => {
    setError("");
    setEntries(null);
    load(() => true);
  };

  return (
    <section
      className={dragging ? "wd-zone dragging" : "wd-zone"}
      aria-label={t("outputs.work.title")}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
    >
      <FilterBar
        selects={
          <Select
            label={t("outputs.filter.bot")}
            value={String(bot)}
            onChange={(v) => {
              setBotId(Number(v));
              go("");
            }}
            options={real.map((b) => ({
              value: String(b.id),
              label: b.name,
            }))}
          />
        }
        search={
          <SearchField
            label={t("outputs.work.search")}
            value={q}
            onChange={setQ}
          />
        }
        tools={
          <span className="wd-tools">
            <IconButton
              icon={FolderPlus}
              label={t("outputs.work.newFolder")}
              onClick={() => setMaking(true)}
            />
            <IconButton
              icon={Upload}
              label={
                uploading
                  ? t("outputs.work.uploading")
                  : t("outputs.work.upload")
              }
              disabled={uploading}
              onClick={() => fileInput.current?.click()}
            />
            <input
              ref={fileInput}
              type="file"
              multiple
              hidden
              tabIndex={-1}
              data-testid="wd-upload-input"
              onChange={(e) => {
                if (e.target.files) void uploadFiles(e.target.files);
                e.target.value = "";
              }}
            />
          </span>
        }
      />
      <nav className="wd-crumbs" aria-label={t("outputs.work.path")}>
        <RowButton onClick={() => go("")}>
          {root || t("outputs.work.root")}
        </RowButton>
        {crumbs.map((c, i) => (
          <span key={join(crumbs.slice(0, i).join("/"), c)}>
            <ChevronRight size={14} aria-hidden="true" />
            <RowButton onClick={() => go(crumbs.slice(0, i + 1).join("/"))}>
              {c}
            </RowButton>
          </span>
        ))}
      </nav>
      {dragging ? (
        <p className="wd-drop-banner">{t("outputs.work.dropHint")}</p>
      ) : null}
      {error ? <ErrorNote text={error} retry={retry} /> : null}
      {entries === null && !error ? <Skeleton rows={4} /> : null}
      {entries?.length === 0 ? (
        <EmptyState icon={FolderOpen} text={t("outputs.work.empty")} />
      ) : null}
      {entries && entries.length > 0 && visible?.length === 0 ? (
        <EmptyState icon={Search} text={t("outputs.work.emptyFiltered")} />
      ) : null}
      {names.length > 0 ? (
        <div className="wd-bar" role="toolbar">
          {picked.length < names.length ? (
            <Button variant="ghost" onClick={() => setPicked(names)}>
              {t("outputs.work.selectAll")}
            </Button>
          ) : null}
          {picked.length > 0 ? (
            <>
              <b>{t("outputs.work.selected", { n: picked.length })}</b>
              <Button variant="danger" onClick={() => setAsking(picked)}>
                <Trash2 size={14} aria-hidden="true" />
                {t("outputs.work.deleteSelected")}
              </Button>
              <Button onClick={() => setPicked([])}>
                {t("outputs.work.clear")}
              </Button>
            </>
          ) : null}
        </div>
      ) : null}
      {visible && visible.length > 0 ? (
        <ul className="wd-list" aria-label={t("outputs.work.title")}>
          {visible.map((e) => {
            const full = join(path, e.name);
            return (
              <WorkDirRow
                key={e.name}
                bot={bot}
                entry={e}
                fullPath={full}
                now={now}
                checked={picked.includes(e.name)}
                onToggle={(on) => toggle(e.name, on)}
                onOpen={() => (e.dir ? go(full) : setOpen(full))}
                onRename={() => setRenaming(e.name)}
                onDelete={() => setAsking([e.name])}
              />
            );
          })}
        </ul>
      ) : null}
      {making ? (
        <WorkDirNameDialog
          bot={bot}
          machine={HOST}
          mode={{ kind: "mkdir", dir: path }}
          onClose={() => setMaking(false)}
          onDone={() => {
            setMaking(false);
            reload.current(() => true);
          }}
        />
      ) : null}
      {renaming ? (
        <WorkDirNameDialog
          bot={bot}
          machine={HOST}
          mode={{
            kind: "rename",
            path: join(path, renaming),
            current: renaming,
          }}
          onClose={() => setRenaming(null)}
          onDone={() => {
            setRenaming(null);
            setPicked([]);
            reload.current(() => true);
          }}
        />
      ) : null}
      {asking && items.length > 0 ? (
        <WorkDirDeleteDialog
          bot={bot}
          machine={HOST}
          items={items}
          onClose={() => setAsking(null)}
          onDone={(gone) => {
            setAsking(null);
            setPicked([]);
            if (
              open &&
              gone.some((g) => open === g || open.startsWith(`${g}/`))
            )
              setOpen(null);
            reload.current(() => true);
          }}
        />
      ) : null}
      {open && guess ? (
        <FilePreview
          file={{
            name: open.split("/").pop() ?? open,
            mime: guess.mime,
            kind: guess.kind,
            bytes:
              entries?.find((e) => join(path, e.name) === open)?.bytes ?? 0,
            viewUrl: workdirUrl(bot, open),
            downloadUrl: workdirUrl(bot, open, true),
          }}
          onClose={() => setOpen(null)}
        />
      ) : null}
    </section>
  );
}
