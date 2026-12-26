import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import { Select } from "../../ui/Select";
import type { Shown } from "./model";

/** Whose schedules the calendar shows; nothing while there is only one Bot to show. */
export function BotFilter({
  shown: { choices, only },
  onPick,
}: {
  shown: Shown;
  onPick: (bot: number | null) => void;
}) {
  const t = useT();
  if (choices.length === 0) return null;
  return (
    <Select
      label={t("schedule.filterBot")}
      value={only === null ? "" : String(only)}
      options={[
        { value: "", label: t("schedule.allBots") },
        ...choices.map((b) => ({
          value: String(b.id),
          label: b.name,
          lead: <BotFace face={b.face} scale={1} />,
        })),
      ]}
      onChange={(v) => onPick(v ? Number(v) : null)}
      search={choices.length > 8}
    />
  );
}
