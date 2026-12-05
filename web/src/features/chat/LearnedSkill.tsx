import { Puzzle, Undo2 } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import { api } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { ListRow } from "../../ui/ListRow";
import { RowActions } from "../../ui/RowActions";
import { reasonOf, toast } from "../../ui/toastStore";

/** Take a learned skill back (M4-29.5): a new one is deleted, a changed one goes back to the version before. */
export async function unlearn(n: MarginNote): Promise<void> {
  if (n.before === null) {
    await api.deleteSkill(n.note_id);
    return;
  }
  await api.restoreSkill(n.note_id, n.before);
}

/**
 * A skill the Bot learned from a job it finished, already in the library
 * (M4-29.5): one line in the margin that opens the skill, with 「不要這個」 in
 * its menu.
 */
export function LearnedSkill({ note }: { note: MarginNote }) {
  useT();
  const [undone, setUndone] = useState(false);
  const title =
    note.before === null
      ? t("skills.learned.line", { name: note.title })
      : t("skills.learned.updated", {
          name: note.title,
          n: note.version ?? 0,
        });
  const undo = () =>
    unlearn(note).then(
      () => {
        setUndone(true);
        toast.saved(t("skills.learned.undone"));
      },
      (e: unknown) => toast.failed(reasonOf(e)),
    );
  return (
    <ListRow
      icon={Puzzle}
      title={title}
      meta={[note.text, undone && t("skills.learned.undone")]}
      href={undone ? undefined : `#/manage/skills/${note.note_id}`}
      actions={
        undone ? null : (
          <RowActions
            items={[
              {
                icon: Undo2,
                label: t("skills.learned.undo"),
                onSelect: () => void undo(),
              },
            ]}
          />
        )
      }
    />
  );
}
