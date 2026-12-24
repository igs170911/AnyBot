import {
  AppWindow,
  Keyboard,
  type LucideIcon,
  MousePointerClick,
  X,
} from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { InstallCard } from "../../lib/api";
import { type Showing, type ShowStep, showApi } from "../../lib/api/show";
import { Dialog } from "../../ui/Dialog";
import { ErrorNote } from "../../ui/ErrorNote";
import { FieldRow } from "../../ui/FieldRow";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { SkillConfirm } from "../../ui/SkillConfirm";
import { TextField } from "../../ui/TextField";
import { reasonOf } from "../../ui/toastStore";

/** A step in words. */
function useWords() {
  const t = useT();
  return (s: ShowStep) => {
    const name = s.name
      ? t("threads.live.show.named", { name: s.name })
      : t("threads.live.show.noName");
    if (s.act === "type")
      return s.text === null
        ? t("threads.live.show.typedHidden", { name })
        : t("threads.live.show.typed", { name, text: s.text });
    if (s.act === "key" || s.act === "open")
      return t(`threads.live.show.act.${s.act}`, { name: s.name });
    return t(`threads.live.show.act.${s.act}`, { name, to: s.to });
  };
}

function iconOf(s: ShowStep): LucideIcon {
  if (s.act === "type" || s.act === "key") return Keyboard;
  if (/click|drag/.test(s.act)) return MousePointerClick;
  return AppWindow;
}

/**
 * What the person showed, step by step: they say what it is for, take out what does not belong, and the Bot's model
 * writes it as a skill, which waits on the same card as any other to be read, changed and kept.
 */
export function TeachDialog({
  thread,
  showing,
  close,
  learned,
}: {
  thread: number;
  showing: Showing;
  close: () => void;
  /** The draft was made: the steps are gone. */
  learned: () => void;
}) {
  const t = useT();
  const words = useWords();
  const [goal, setGoal] = useState("");
  const [out, setOut] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [wrong, setWrong] = useState("");
  const [card, setCard] = useState<InstallCard | null>(null);
  const kept = showing.steps.flatMap((s, i) =>
    out.includes(i) ? [] : [{ s, i }],
  );
  const finish = () => {
    close();
    learned();
  };
  if (card)
    return (
      <SkillConfirm card={card} editable close={finish} installed={() => {}} />
    );
  const learn = () => {
    setBusy(true);
    setWrong("");
    showApi
      .learn(
        thread,
        goal.trim(),
        kept.map((k) => k.i),
      )
      .then(setCard)
      .catch((e: unknown) => setWrong(reasonOf(e)))
      .finally(() => setBusy(false));
  };
  return (
    <Dialog
      title={t("threads.live.show.title")}
      onClose={close}
      confirm={{
        label: t(
          busy ? "threads.live.show.writing" : "threads.live.show.learn",
        ),
        disabled: busy || !goal.trim() || kept.length === 0,
        onClick: learn,
      }}
    >
      <FieldRow label={t("threads.live.show.goal")} stacked>
        <TextField
          aria-label={t("threads.live.show.goal")}
          placeholder={t("threads.live.show.goalHint")}
          value={goal}
          disabled={busy}
          onChange={(e) => setGoal(e.target.value)}
        />
      </FieldRow>
      <p className="sub">{t("threads.live.show.check")}</p>
      {showing.full ? (
        <p className="sub">
          {t("threads.live.show.full", { n: showing.steps.length })}
        </p>
      ) : null}
      <div className="live-steps">
        {kept.map(({ s, i }) => (
          <ListRow
            key={i}
            icon={iconOf(s)}
            title={words(s)}
            whole
            meta={[s.place]}
            actions={
              <IconButton
                icon={X}
                label={t("threads.live.show.remove", { what: words(s) })}
                disabled={busy}
                onClick={() => setOut([...out, i])}
              />
            }
          />
        ))}
      </div>
      {wrong ? <ErrorNote text={wrong} /> : null}
    </Dialog>
  );
}
