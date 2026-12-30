import { Eye, Puzzle } from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { api, type InstallCard } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { ListRow } from "../../ui/ListRow";
import { RowActions } from "../../ui/RowActions";
import { SkillConfirm } from "../../ui/SkillConfirm";

/**
 * A Bot's repair proposal for a non-Bot skill (manual, market, upload, or built-in):
 * stays as a pending confirmation card so the person decides before any new version is installed.
 */
export function SkillProposeNote({ note }: { note: MarginNote }) {
  useT();
  const [card, setCard] = useState<InstallCard | null | undefined>(undefined);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    api
      .pendingSkill(note.note_id)
      .then(setCard)
      .catch(() => setCard(null));
  }, [note.note_id]);

  const title = t("skills.learned.propose", {
    name: note.title,
    n: note.version ?? 0,
  });
  return (
    <>
      <ListRow
        icon={Puzzle}
        title={title}
        meta={[note.text, card === null && t("skills.learned.reviewed")]}
        actions={
          card ? (
            <RowActions
              primary={{
                icon: Eye,
                label: t("skills.learned.review"),
                onClick: () => setOpen(true),
              }}
            />
          ) : null
        }
      />
      {open && card ? (
        <SkillConfirm
          card={card}
          editable
          close={() => setOpen(false)}
          installed={() => {
            setOpen(false);
            setCard(null);
          }}
        />
      ) : null}
    </>
  );
}
