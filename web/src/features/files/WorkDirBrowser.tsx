import { ChevronRight, Download, Folder, FolderOpen } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type DirEntry, workdirUrl } from "../../lib/activityApi";
import { humanBytes, whenText } from "../../lib/activityState";
import { ApiError, type Bot } from "../../lib/api";
import { EmptyState } from "../../ui/EmptyState";
import { FilterBar } from "../../ui/FilterBar";
import { KindIcon } from "../../ui/files/fileBits";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { guessType } from "../../ui/files/mime";
import { RowButton } from "../../ui/RowButton";
import { Select } from "../../ui/Select";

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
  useEffect(() => {
    if (bot === null) return;
    let live = true;
    setEntries(null);
    setError("");
    activityApi
      .workdir(bot, path, machine)
      .then((r) => {
        if (!live) return;
        setEntries(r.entries);
        setRoot(r.root);
      })
      .catch(
        (e) =>
          live &&
          setError(e instanceof ApiError ? e.message : t("tasks.loadFailed")),
      );
    return () => {
      live = false;
    };
  }, [bot, path, machine, t]);
  if (bot === null)
    return <EmptyState icon={FolderOpen} text={t("outputs.work.noBots")} />;
  const crumbs = path ? path.split("/") : [];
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
                setPath("");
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
                setPath("");
              }}
              options={[{ value: "host", label: t("outputs.work.host") }]}
            />
          </>
        }
      />
      <nav className="wd-crumbs" aria-label={t("outputs.work.path")}>
        <RowButton onClick={() => setPath("")}>
          {root || t("outputs.work.root")}
        </RowButton>
        {crumbs.map((c, i) => (
          <span key={join(crumbs.slice(0, i).join("/"), c)}>
            <ChevronRight size={14} />
            <RowButton
              onClick={() => setPath(crumbs.slice(0, i + 1).join("/"))}
            >
              {c}
            </RowButton>
          </span>
        ))}
      </nav>
      {error ? <p className="msg bad">{error}</p> : null}
      {entries?.length === 0 ? (
        <EmptyState icon={FolderOpen} text={t("outputs.work.empty")} />
      ) : null}
      <ul className="wd-list" aria-label={t("outputs.work.title")}>
        {entries?.map((e) => (
          <li key={e.name}>
            <RowButton
              className="wd-row"
              onClick={() =>
                e.dir
                  ? setPath(join(path, e.name))
                  : setOpen(join(path, e.name))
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
          </li>
        ))}
      </ul>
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
