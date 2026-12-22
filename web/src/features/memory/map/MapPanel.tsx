import { X } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import {
  type MapNode,
  memoryApi,
  type NoteDetail,
} from "../../../lib/memoryApi";
import { go } from "../../../lib/router";
import { Button } from "../../../ui/Button";
import { Disclosure } from "../../../ui/Disclosure";
import { ErrorNote } from "../../../ui/ErrorNote";
import { IconButton } from "../../../ui/IconButton";
import { ListRow } from "../../../ui/ListRow";
import { Markdown } from "../../../ui/markdown/Markdown";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";

function Panel({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <div className="mem-map-side" aria-live="polite">
      <Section
        title={title}
        action={
          <IconButton icon={X} label={t("common.close")} onClick={onClose} />
        }
      >
        {children}
      </Section>
    </div>
  );
}

/** What a search found, or what a reply used: press one to see it on the map. */
export function NoteList({
  title,
  notes,
  onPick,
  onClose,
}: {
  title: string;
  notes: MapNode[];
  onPick: (id: number) => void;
  onClose: () => void;
}) {
  const t = useT();
  return (
    <Panel title={title} onClose={onClose}>
      {notes.length === 0 ? (
        <p className="sub">{t("memory.map.none")}</p>
      ) : (
        <div className="mem-list">
          {notes.map((n) => (
            <ListRow
              key={n.id}
              title={n.title}
              meta={[t(`memory.kind.${n.kind}`)]}
              onToggle={() => onPick(n.id)}
            />
          ))}
        </div>
      )}
    </Panel>
  );
}

type Related = { id: number; title: string; how: string };

/** `[[title]]` as plain words: the notes it names are listed below. */
const unlinked = (body: string) => body.replace(/\[\[([^\]]+)\]\]/g, "$1");

/** The notes joined to `d` by a link either way or alike in meaning, each once. */
function relatedTo(d: NoteDetail, linked: string, alike: string): Related[] {
  const all: Related[] = [
    ...d.links.flatMap((l) =>
      l.target === null ? [] : [{ id: l.target, title: l.title, how: linked }],
    ),
    ...d.backlinks.map((b) => ({ id: b.id, title: b.title, how: linked })),
    ...(d.similar ?? []).map((s) => ({
      id: s.id,
      title: s.title,
      how: alike,
    })),
  ];
  return all.filter(
    (r, i) => r.id !== d.note.id && all.findIndex((x) => x.id === r.id) === i,
  );
}

/** The note pressed on the map, read without leaving it. */
export function NotePeek({
  node,
  isJournal,
  onPick,
  onClose,
}: {
  node: MapNode;
  /** Journals are many: they are folded away under the rest. */
  isJournal: (id: number) => boolean;
  onPick: (id: number) => void;
  onClose: () => void;
}) {
  const t = useT();
  const [d, setD] = useState<NoteDetail | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    setD(null);
    setFailed(false);
    memoryApi.note(node.id).then(
      (n) => live && setD(n),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [node.id]);
  const related = d
    ? relatedTo(d, t("memory.note.links"), t("memory.map.alike"))
    : [];
  const days = related.filter((r) => isJournal(r.id));
  const near = related.filter((r) => !isJournal(r.id));
  const row = (r: Related) => (
    <ListRow
      key={r.id}
      title={r.title}
      meta={[r.how]}
      onToggle={() => onPick(r.id)}
    />
  );
  return (
    <Panel title={node.title} onClose={onClose}>
      {failed ? (
        <ErrorNote text={t("memory.note.gone")} />
      ) : d === null ? (
        <Skeleton rows={3} />
      ) : (
        <>
          <Markdown text={unlinked(d.note.body)} />
          <Button onClick={() => go(`#/memory/${node.id}`)}>
            {t("memory.map.read")}
          </Button>
          {related.length > 0 ? (
            <div className="mem-list">
              <b>{t("memory.map.related")}</b>
              {near.map(row)}
              {days.length > 0 ? (
                <Disclosure
                  title={`${t("memory.kind.journal")} ${days.length}`}
                >
                  {days.map(row)}
                </Disclosure>
              ) : null}
            </div>
          ) : null}
        </>
      )}
    </Panel>
  );
}
