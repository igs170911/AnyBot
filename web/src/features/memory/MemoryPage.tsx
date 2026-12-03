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
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import { onServerEvent } from "../../lib/eventStream";
import {
  type MemoryFilter,
  type MemoryList,
  memoryApi,
  NO_MEMORY_FILTER,
  type NoteSummary,
} from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { FilterBar } from "../../ui/FilterBar";
import { ListRow } from "../../ui/ListRow";
import { NoteEditDialog } from "../../ui/NoteEditDialog";
import { useNoteDelete } from "../../ui/noteDelete";
import { Page } from "../../ui/Page";
import { RowActions } from "../../ui/RowActions";
import { SearchField } from "../../ui/SearchField";
import { Skeleton } from "../../ui/Skeleton";
import { Tag } from "../../ui/Tag";
import { TextField } from "../../ui/TextField";
import { saving } from "../../ui/toastStore";
import { MemoryFilters } from "./MemoryFilters";
import { Suggestions } from "./Suggestions";
import { titleOf } from "./titleOf";
import "./memory.css";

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
  const del = useNoteDelete({ changed });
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
          onSelect: () => del.ask({ id: note.id, title: note.title }),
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
          note.uses > 0
            ? t("memory.list.used", { n: note.uses })
            : t("memory.list.neverUsed"),
        ]}
        status={note.pinned ? <Tag>{t("memory.list.pinned")}</Tag> : undefined}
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
      {del.dialog}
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
export function MemoryPage() {
  const t = useT();
  const [filter, setFilter] = useState<MemoryFilter>(NO_MEMORY_FILTER);
  const [data, setData] = useState<MemoryList | null>(null);
  const [failed, setFailed] = useState(false);
  const [text, setText] = useState("");
  const [now, setNow] = useState(() => Date.now());
  const latest = useRef(0);
  const load = useCallback(() => {
    const mine = ++latest.current;
    memoryApi
      .list(filter)
      .then((d) => {
        if (mine !== latest.current) return;
        setData(d);
        setFailed(false);
        setNow(Date.now());
      })
      .catch(() => mine === latest.current && setFailed(true));
  }, [filter]);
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
  const add = async () => {
    const body = text.trim();
    if (!body) return;
    const made = await saving(() => memoryApi.create(titleOf(body), body));
    if (made) {
      setText("");
      load();
    }
  };
  const notes = (data?.notes ?? []).filter(
    (n) => filter.scope === "any" || n.scope === filter.scope,
  );
  const s = data?.stats;
  const filtered = JSON.stringify(filter) !== JSON.stringify(NO_MEMORY_FILTER);
  return (
    <Page title={t("memory.title")}>
      <div className="mem-add">
        <TextField
          aria-label={t("memory.list.addLabel")}
          placeholder={t("memory.list.addPlaceholder")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void add()}
        />
        <Button
          variant="primary"
          disabled={!text.trim()}
          onClick={() => void add()}
        >
          {t("memory.list.add")}
        </Button>
      </div>
      {s ? (
        <p className="sub mem-stats">
          {t("memory.list.stats", {
            notes: s.notes,
            chunks: s.chunks,
            tokens: s.pinned_tokens,
            budget: s.pinned_budget,
          })}
          {s.pinned_tokens > s.pinned_budget
            ? ` ${t("memory.list.overBudget", { budget: s.pinned_budget })}`
            : ""}
        </p>
      ) : null}
      <FilterBar
        selects={<MemoryFilters value={filter} onChange={setFilter} />}
        search={
          <SearchField
            label={t("memory.list.search")}
            value={filter.q}
            onChange={(q) => setFilter({ ...filter, q })}
          />
        }
      />
      {filter.show !== "deleted" ? <Suggestions changed={load} /> : null}
      {failed ? (
        <ErrorNote text={t("memory.list.loadFailed")} retry={load} />
      ) : data === null ? (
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
    </Page>
  );
}
