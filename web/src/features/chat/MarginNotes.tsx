import { Pencil, Undo2 } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import type { MarginNote } from "../../lib/chatTypes";
import { memoryApi } from "../../lib/memoryApi";
import { Disclosure } from "../../ui/Disclosure";
import { ListRow } from "../../ui/ListRow";
import { NoteEditDialog } from "../../ui/NoteEditDialog";
import { RowActions } from "../../ui/RowActions";
import { reasonOf, toast } from "../../ui/toastStore";
import { LearnedSkill } from "./LearnedSkill";
import { RuleProposeStep } from "./RuleProposeStep";
import { SkillProposeNote } from "./SkillProposeNote";

/** The line for one note the tidying wrote. */
export function noteLine(n: MarginNote): string {
  if (
    n.action === "rule" ||
    n.action === "skill" ||
    n.action === "skill_propose"
  )
    return n.text;
  const key = {
    add: "memory.margin.added",
    append: "memory.margin.appended",
    update: "memory.margin.updated",
    stale: "memory.margin.stale",
  }[n.action] as "memory.margin.added";
  return t(key, { title: n.title });
}

/** Put a note back as it was before the tidying wrote it (FR-mem-27): a new note is deleted, a changed one goes back to the earlier version. */
export async function undoNote(n: MarginNote): Promise<void> {
  if (n.action === "add" || n.before === null) {
    await memoryApi.remove(n.note_id);
    return;
  }
  const d = await memoryApi.note(n.note_id);
  const old = d.versions.find((v) => v.id === n.before);
  if (!old) throw new Error(t("memory.note.gone"));
  // going back over what was written after it would lose that
  const newest = Math.max(...d.versions.map((v) => v.id));
  if (n.version !== null && newest !== n.version)
    throw new Error(t("memory.margin.changedSince"));
  await memoryApi.update(n.note_id, {
    body: old.body,
    expected_revision: d.note.revision,
  });
}

function Line({
  note,
  undone,
  onUndone,
}: {
  note: MarginNote;
  undone: boolean;
  onUndone: () => void;
}) {
  const [editing, setEditing] = useState(false);
  if (note.action === "rule") {
    return <RuleProposeStep ruleId={note.note_id} why={note.text} />;
  }
  if (note.action === "skill") {
    return <LearnedSkill note={note} />;
  }
  if (note.action === "skill_propose") {
    return <SkillProposeNote note={note} />;
  }
  const undo = () =>
    undoNote(note).then(
      () => {
        onUndone();
        toast.saved(t("memory.margin.undone"));
      },
      (e: unknown) => toast.problem(reasonOf(e)),
    );
  return (
    <>
      <ListRow
        title={noteLine(note)}
        meta={[note.text, undone && t("memory.margin.undone")]}
        href={`#/memory/${note.note_id}`}
        actions={
          undone ? null : (
            <RowActions
              primary={{
                icon: Pencil,
                label: t("memory.margin.edit"),
                onClick: () => setEditing(true),
              }}
              items={[
                {
                  icon: Undo2,
                  label: t("memory.margin.undo"),
                  onSelect: () => void undo(),
                },
              ]}
            />
          )
        }
      />
      {editing ? (
        <NoteEditDialog
          id={note.note_id}
          title={note.title}
          onClose={() => setEditing(false)}
        />
      ) : null}
    </>
  );
}

/**
 * What the background tidying wrote after a conversation, as one line in the
 * margin: 「記下了 N 件事」 that opens to each note, which can be undone or edited.
 */
export function MarginNotes({
  items,
  bare,
}: {
  items: MarginNote[];
  /** Only the notes: the answer they follow folds them under its own line. */
  bare?: boolean;
}) {
  useT();
  const [undone, setUndone] = useState<Set<number>>(new Set());
  const lines = items.map((n) => (
    <Line
      key={`${n.note_id}-${n.version}`}
      note={n}
      undone={undone.has(n.note_id)}
      onUndone={() => setUndone(new Set(undone).add(n.note_id))}
    />
  ));
  if (items.length === 0) return null;
  if (bare)
    return (
      <div className="mem-used" data-margin-note>
        {lines}
      </div>
    );
  return (
    <div className="mem-used" data-margin-note>
      {items.length === 1 ? (
        lines
      ) : (
        <Disclosure title={t("memory.margin.sum", { n: items.length })}>
          {lines}
        </Disclosure>
      )}
    </div>
  );
}
