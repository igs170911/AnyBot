import { Puzzle } from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { api, type InstallCard } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import { SkillConfirm } from "../../ui/SkillConfirm";

/**
 * A save_skill call: the Bot's draft waits on the same card as any other skill
 * (FR-skill-6), here with SKILL.md open to change (FR-skill-18). Once it is
 * saved or turned down the line only says it was handled.
 */
export function SkillSaveStep({
  pendingId,
  name,
}: {
  pendingId: number;
  name: string;
}) {
  useT();
  const [card, setCard] = useState<InstallCard | null | undefined>(undefined);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    api
      .pendingSkill(pendingId)
      .then(setCard)
      .catch(() => setCard(null));
  }, [pendingId]);
  const line = (
    <>
      <Puzzle size={13} />
      <b>{t("skills.save.line", { name })}</b>
    </>
  );
  return (
    <>
      {card ? (
        <RowButton
          className="step-line step-skill"
          onClick={() => setOpen(true)}
        >
          {line}
          <span className="step-args">{t("skills.save.review")}</span>
        </RowButton>
      ) : (
        <span className="step-line step-skill">
          {line}
          {card === null ? (
            <span className="step-args">{t("skills.save.gone")}</span>
          ) : null}
        </span>
      )}
      {open && card ? (
        <SkillConfirm
          card={card}
          editable
          close={() => setOpen(false)}
          installed={() => setCard(null)}
        />
      ) : null}
    </>
  );
}
