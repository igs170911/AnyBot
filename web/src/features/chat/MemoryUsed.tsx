import { Pencil, Trash2, Waypoints } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import type { MemoryUse } from "../../lib/api";
import { memoryApi } from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import { ListRow } from "../../ui/ListRow";
import { NoteEditDialog } from "../../ui/NoteEditDialog";
import { RowActions } from "../../ui/RowActions";
import { deleteNote } from "../../ui/undoDelete";

/** Why a chunk of memory came along with the message: the reasons as short phrases (FR-mem-29). */
export function whyText(m: MemoryUse): string[] {
  const out = [t("memory.why.place", { n: m.place })];
  if (m.text_rank !== null) out.push(t("memory.why.text", { n: m.text_rank }));
  if (m.coverage > 0)
    out.push(t("memory.why.coverage", { n: Math.round(m.coverage * 100) }));
  if (m.vec_rank)
    out.push(
      t("memory.why.meaning", {
        n: m.vec_rank,
        sim: (m.similarity ?? 0).toFixed(2),
      }),
    );
  if (m.via) out.push(t("memory.why.via", { title: m.via }));
  if (m.pinned) out.push(t("memory.why.pinned"));
  if (m.recent) out.push(t("memory.why.recent"));
  if (m.stale) out.push(t("memory.why.stale"));
  return out;
}

/**
 * Under a message: 「用了 N 段記憶」. Opened, it lists each chunk with the note it
 * is from and why it was found; each can be edited or deleted on the spot.
 */
export function MemoryUsed({ items }: { items: MemoryUse[] }) {
  useT();
  const [editing, setEditing] = useState<MemoryUse | null>(null);
  const [gone, setGone] = useState<Set<number>>(new Set());
  const verify = () => {
    const ids = [...new Set(items.map((m) => m.note_id))];
    void Promise.all(
      ids.map((id) =>
        memoryApi.note(id).then(
          () => null,
          () => id,
        ),
      ),
    ).then((missing) =>
      setGone(new Set(missing.filter((id): id is number => id !== null))),
    );
  };
  if (items.length === 0) return null;
  return (
    <div className="mem-used" data-memory-used>
      <Disclosure title={t("memory.used", { n: items.length })}>
        {items.map((m) => {
          const missing = gone.has(m.note_id);
          return (
            <ListRow
              key={m.chunk_id}
              title={
                m.heading && m.heading !== m.title
                  ? `${m.title} › ${m.heading}`
                  : m.title
              }
              meta={[m.text, ...whyText(m)]}
              href={missing ? undefined : `#/memory/${m.note_id}`}
              actions={
                missing ? null : (
                  <RowActions
                    primary={{
                      icon: Pencil,
                      label: t("memory.edit"),
                      onClick: () => setEditing(m),
                    }}
                    items={[
                      {
                        icon: Trash2,
                        label: t("memory.delete"),
                        danger: true,
                        onSelect: () =>
                          void deleteNote(
                            { id: m.note_id, title: m.title },
                            { gone: verify, back: verify },
                          ),
                      },
                    ]}
                  />
                )
              }
            />
          );
        })}
        <Button
          variant="ghost"
          size="sm"
          onClick={() => {
            const ids = [...new Set(items.map((m) => m.note_id))];
            location.hash = `#/memory/map/${ids.join(",")}`;
          }}
        >
          <Waypoints size={16} aria-hidden="true" />
          {t("memory.map.onMap")}
        </Button>
      </Disclosure>
      {editing ? (
        <NoteEditDialog
          id={editing.note_id}
          title={editing.title}
          onClose={() => setEditing(null)}
        />
      ) : null}
    </div>
  );
}
