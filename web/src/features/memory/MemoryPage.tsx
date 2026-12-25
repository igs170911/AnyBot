import {
  Brain,
  CalendarDays,
  FolderKanban,
  Hash,
  Pencil,
  Pin,
  PinOff,
  RotateCcw,
  Trash2,
  User,
  Waypoints,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import { api, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import {
  type MemoryFilter,
  type MemoryList,
  type MemorySide,
  memoryApi,
  NO_MEMORY_FILTER,
  type NoteSummary,
} from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { NoteEditDialog } from "../../ui/NoteEditDialog";
import { Page } from "../../ui/Page";
import { RowActions } from "../../ui/RowActions";
import { SearchField } from "../../ui/SearchField";
import { Segmented } from "../../ui/Segmented";
import { Select } from "../../ui/Select";
import { Skeleton } from "../../ui/Skeleton";
import { StatusPill } from "../../ui/StatusPill";
import { Tag } from "../../ui/Tag";
import { TextField } from "../../ui/TextField";
import { saving } from "../../ui/toastStore";
import { deleteNote } from "../../ui/undoDelete";
import { EmbedSection } from "./EmbedSection";
import { MemoryFilters } from "./MemoryFilters";
import { Probe } from "./Probe";
import { Suggestions } from "./Suggestions";
import { titleOf } from "./titleOf";
import "./memory.css";
import { isEnter } from "../../lib/ime";

const NO_STATS = {
  notes: 0,
  chunks: 0,
  pinned: 0,
  deleted: 0,
  pinned_tokens: 0,
  pinned_budget: 2000,
};

const KIND_ICON = {
  person: User,
  project: FolderKanban,
  topic: Hash,
  journal: CalendarDays,
} as const;

/** One note of the list, with what can be done to it. */
function NoteRow({
  note,
  now,
  changed,
}: {
  note: NoteSummary;
  now: number;
  changed: () => void;
}) {
  const t = useT();
  const [editing, setEditing] = useState(false);
  const gone = note.deleted_ms !== null;
  const items = gone
    ? [
        {
          icon: RotateCcw,
          label: t("memory.list.restore"),
          onSelect: () =>
            void saving(() => memoryApi.restore(note.id)).then(changed),
        },
      ]
    : [
        {
          icon: note.pinned ? PinOff : Pin,
          label: note.pinned ? t("memory.list.unpin") : t("memory.list.pin"),
          onSelect: () =>
            void saving(() =>
              memoryApi.update(note.id, { pinned: !note.pinned }),
            ).then(changed),
        },
        {
          icon: Trash2,
          label: t("memory.delete"),
          danger: true,
          onSelect: () =>
            void deleteNote(note, { gone: changed, back: changed }),
        },
      ];
  return (
    <>
      <ListRow
        icon={KIND_ICON[note.kind]}
        title={note.title}
        href={gone ? undefined : `#/memory/${note.id}`}
        meta={[
          t(`memory.kind.${note.kind}`),
          note.scope === "all" ? t("memory.scope.all") : undefined,
          note.preview,
          note.uses > 0 ? t("memory.list.used", { n: note.uses }) : undefined,
        ]}
        status={
          note.left_out ? (
            <StatusPill status="wait">{t("memory.list.leftOut")}</StatusPill>
          ) : note.pinned ? (
            <Tag>{t("memory.list.pinned")}</Tag>
          ) : undefined
        }
        time={whenText(note.deleted_ms ?? note.updated_ms, now)}
        actions={
          <RowActions
            primary={
              gone
                ? undefined
                : {
                    icon: Pencil,
                    label: t("memory.edit"),
                    onClick: () => setEditing(true),
                  }
            }
            items={items}
          />
        }
      />
      {editing ? (
        <NoteEditDialog
          id={note.id}
          title={note.title}
          onClose={() => setEditing(false)}
          onSaved={changed}
        />
      ) : null}
    </>
  );
}

/** The 記憶 page: add something to remember, filters, the notes, and tidy-up suggestions. */
export function MemoryPage({ bot: wanted }: { bot?: number }) {
  const t = useT();
  const [side, setSide] = useState<"own" | "shared">("own");
  const [known, setBots] = useState<Bot[] | null>(null);
  const [botsFailed, setBotsFailed] = useState(false);
  const bots = known ?? [];
  const [picked, setPicked] = useState<number | undefined>(wanted);
  const loadBots = useCallback(() => {
    setBotsFailed(false);
    api
      .bots()
      .then((all) => setBots(all.filter((b) => b.kind === "bot")))
      .catch(() => setBotsFailed(true));
  }, []);
  useEffect(loadBots, [loadBots]);
  useEffect(() => {
    if (wanted !== undefined) {
      setPicked(wanted);
      setSide("own");
    }
  }, [wanted]);
  const botId = picked ?? bots[0]?.id;
  const whereKey = JSON.stringify(
    side === "shared"
      ? { side: "shared" }
      : botId === undefined
        ? null
        : { side: "own", bot: botId },
  );
  const where: MemorySide | null = useMemo(
    () => JSON.parse(whereKey),
    [whereKey],
  );
  const [filter, setFilter] = useState<MemoryFilter>(NO_MEMORY_FILTER);
  const [data, setData] = useState<MemoryList | null>(null);
  const [failed, setFailed] = useState(false);
  const [text, setText] = useState("");
  const [now, setNow] = useState(() => Date.now());
  const latest = useRef(0);
  const load = useCallback(() => {
    const mine = ++latest.current;
    const there: MemorySide | null = JSON.parse(whereKey);
    if (!there) {
      setData({ stats: NO_STATS, notes: [] });
      return;
    }
    memoryApi
      .list(there, filter)
      .then((d) => {
        if (mine !== latest.current) return;
        setData(d);
        setFailed(false);
        setNow(Date.now());
      })
      .catch(() => mine === latest.current && setFailed(true));
  }, [filter, whereKey]);
  useEffect(load, [load]);
  const again = useRef(load);
  again.current = load;
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "memory.changed") again.current();
      }),
    [],
  );
  // search by meaning is getting ready in the background: look again until it is
  const meaning = data?.stats.meaning?.state;
  const coming =
    meaning === "fetching" ||
    meaning === "indexing" ||
    (meaning === "waiting" && (data?.stats.chunks ?? 0) > 0);
  useEffect(() => {
    if (!coming) return;
    const id = setInterval(() => again.current(), 3000);
    return () => clearInterval(id);
  }, [coming]);
  const add = async () => {
    const body = text.trim();
    if (!body) return;
    const made = await saving(() =>
      memoryApi.create(
        titleOf(body),
        body,
        where?.side === "own" ? where.bot : undefined,
      ),
    );
    if (made) {
      setText("");
      load();
    }
  };
  const notes = data?.notes ?? [];
  const s = data?.stats;
  const filtered = JSON.stringify(filter) !== JSON.stringify(NO_MEMORY_FILTER);
  // nothing remembered (nor deleted): only whose memory it is can be chosen
  const bare = !!data && !filtered && notes.length === 0 && !s?.deleted;
  const who =
    side === "own" && bots.length > (bare ? 1 : 0) ? (
      <Select
        label={t("memory.side.bot")}
        value={String(botId ?? "")}
        onChange={(v) => setPicked(Number(v))}
        options={bots.map((b) => ({ value: String(b.id), label: b.name }))}
      />
    ) : null;
  return (
    <Page
      title={t("memory.title")}
      tabs={
        <Segmented<"own" | "shared">
          label={t("memory.title")}
          value={side}
          onChange={setSide}
          options={[
            {
              value: "own",
              label: t("memory.side.own", {
                name:
                  bots.find((b) => b.id === botId)?.name ??
                  t("memory.scope.bot"),
              }),
            },
            { value: "shared", label: t("memory.side.shared") },
          ]}
        />
      }
    >
      <div className="mem-add">
        <TextField
          aria-label={t("memory.list.addLabel")}
          placeholder={t("memory.list.addPlaceholder")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => isEnter(e) && void add()}
        />
        <Button
          variant="primary"
          disabled={!text.trim()}
          onClick={() => void add()}
        >
          {t("memory.list.add")}
        </Button>
      </div>
      {s && s.notes > 0 ? (
        <p className="sub mem-stats">
          {[
            t("memory.list.stats", { notes: s.notes }),
            (s.pinned_tokens > s.pinned_budget ||
              notes.some((n) => n.left_out)) &&
              t("memory.list.overBudget"),
            s.meaning &&
              s.meaning.state !== "ready" &&
              t(`memory.meaning.${s.meaning.state}`, {
                done: s.meaning.done ?? 0,
                total: s.meaning.total ?? 0,
              }),
          ]
            .filter(Boolean)
            .join("・")}
        </p>
      ) : null}
      {bare ? (
        <div>{who}</div>
      ) : (
        <FilterBar
          selects={
            <>
              {who}
              <MemoryFilters value={filter} onChange={setFilter} />
            </>
          }
          search={
            <SearchField
              label={t("memory.list.search")}
              value={filter.q}
              onChange={(q) => setFilter({ ...filter, q })}
            />
          }
          tools={
            <IconButton
              icon={Waypoints}
              label={t("memory.map.open")}
              onClick={() => {
                location.hash = "#/memory/map";
              }}
            />
          }
        />
      )}
      {filter.show !== "deleted" && where ? (
        <Suggestions changed={load} where={where} />
      ) : null}
      {where === null && botsFailed ? (
        <ErrorNote text={t("bots.loadFailed")} retry={loadBots} />
      ) : failed ? (
        <ErrorNote text={t("memory.list.loadFailed")} retry={load} />
      ) : data === null || (where === null && known === null) ? (
        <Skeleton rows={4} />
      ) : notes.length === 0 ? (
        <EmptyState
          icon={Brain}
          text={
            filtered ? t("memory.list.emptyFiltered") : t("memory.list.empty")
          }
        />
      ) : (
        <div className="mem-list">
          {notes.map((n) => (
            <NoteRow key={n.id} note={n} now={now} changed={load} />
          ))}
        </div>
      )}
      <Disclosure title={t("memory.advanced")}>
        <Probe bot={where?.side === "own" ? where.bot : undefined} />
        <EmbedSection />
      </Disclosure>
    </Page>
  );
}
