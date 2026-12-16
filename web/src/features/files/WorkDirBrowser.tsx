import {
  ChevronRight,
  Download,
  Folder,
  FolderOpen,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type DirEntry, workdirUrl } from "../../lib/activityApi";
import { humanBytes, whenText } from "../../lib/activityState";
import { ApiError, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { EmptyState } from "../../ui/EmptyState";
import { FilterBar } from "../../ui/FilterBar";
import { KindIcon } from "../../ui/files/fileBits";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { guessType } from "../../ui/files/mime";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { Select } from "../../ui/Select";
import { WorkDirDeleteDialog } from "./WorkDirDeleteDialog";

/** `a/b` plus `c` is `a/b/c`; the folder itself is the empty path. */
function join(dir: string, name: string): string {
  return dir ? `${dir}/${name}` : name;
}

/** Browse the work folder of a Bot on a machine: open any file, download anything. */
export function WorkDirBrowser({ bots }: { bots: Bot[] }) {
  const t = useT();
  const real = bots.filter((b) => b.kind === "bot");
  const [botId, setBotId] = useState<number | null>(null);
  const bot = botId ?? real[0]?.id ?? null;
  const [machine, setMachine] = useState("host");
  const [path, setPath] = useState("");
  const [entries, setEntries] = useState<DirEntry[] | null>(null);
  const [root, setRoot] = useState("");
  const [error, setError] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [now] = useState(() => Date.now());
  const [picked, setPicked] = useState<string[]>([]);
  const [asking, setAsking] = useState<string[] | null>(null);
  const load = useCallback(
    (live: () => boolean) => {
      if (bot === null) return;
      activityApi
        .workdir(bot, path, machine)
        .then((r) => {
          if (!live()) return;
          setEntries(r.entries);
          setRoot(r.root);
        })
        .catch(
          (e) =>
            live() &&
            setError(e instanceof ApiError ? e.message : t("tasks.loadFailed")),
        );
    },
    [bot, path, machine, t],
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
        if (e.kind === "workdir.deleted" && e.bot_id === bot)
          reload.current(() => true);
      }),
    [bot],
  );
  if (bot === null)
    return <EmptyState icon={FolderOpen} text={t("outputs.work.noBots")} />;
  // the selection is of one folder of one Bot: it never follows a move
  const go = (next: string) => {
    setPath(next);
    setPicked([]);
  };
  const crumbs = path ? path.split("/") : [];
  const names = entries?.map((e) => e.name) ?? [];
  const items = (entries ?? [])
    .filter((e) => (asking ?? []).includes(e.name))
    .map((e) => ({ path: join(path, e.name), name: e.name, dir: e.dir }));
  const toggle = (name: string, on: boolean) =>
    setPicked((p) => (on ? [...p, name] : p.filter((n) => n !== name)));
  const guess = open ? guessType(open) : null;
  return (
    <>
      <FilterBar
        selects={
          <>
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
            <Select
              label={t("outputs.work.machine")}
              value={machine}
              onChange={(m) => {
                setMachine(m);
                go("");
              }}
              options={[{ value: "host", label: t("outputs.work.host") }]}
            />
          </>
        }
      />
      <nav className="wd-crumbs" aria-label={t("outputs.work.path")}>
        <RowButton onClick={() => go("")}>
          {root || t("outputs.work.root")}
        </RowButton>
        {crumbs.map((c, i) => (
          <span key={join(crumbs.slice(0, i).join("/"), c)}>
            <ChevronRight size={14} />
            <RowButton onClick={() => go(crumbs.slice(0, i + 1).join("/"))}>
              {c}
            </RowButton>
          </span>
        ))}
      </nav>
      {error ? <p className="msg bad">{error}</p> : null}
      {entries?.length === 0 ? (
        <EmptyState icon={FolderOpen} text={t("outputs.work.empty")} />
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
                <Trash2 size={14} />
                {t("outputs.work.deleteSelected")}
              </Button>
              <Button onClick={() => setPicked([])}>
                {t("outputs.work.clear")}
              </Button>
            </>
          ) : null}
        </div>
      ) : null}
      <ul className="wd-list" aria-label={t("outputs.work.title")}>
        {entries?.map((e) => (
          <li key={e.name}>
            <Checkbox
              label={t("outputs.work.pick", { name: e.name })}
              checked={picked.includes(e.name)}
              onChange={(on) => toggle(e.name, on)}
            />
            <RowButton
              className="wd-row"
              onClick={() =>
                e.dir ? go(join(path, e.name)) : setOpen(join(path, e.name))
              }
            >
              {e.dir ? (
                <Folder size={18} />
              ) : (
                <KindIcon kind={guessType(e.name).kind} size={18} />
              )}
              <b>{e.name}</b>
              <span className="sub">
                {e.dir ? "" : humanBytes(e.bytes)} {whenText(e.mtime_ms, now)}
              </span>
            </RowButton>
            {e.dir ? null : (
              <a
                className="btn sm"
                href={workdirUrl(bot, join(path, e.name), true)}
                download={e.name}
                aria-label={`${t("outputs.download")} ${e.name}`}
              >
                <Download size={14} />
              </a>
            )}
            <IconButton
              icon={Trash2}
              label={t("outputs.work.delete", { name: e.name })}
              onClick={() => setAsking([e.name])}
            />
          </li>
        ))}
      </ul>
      {asking && items.length > 0 ? (
        <WorkDirDeleteDialog
          bot={bot}
          machine={machine}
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
    </>
  );
}
