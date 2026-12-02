import { LayoutGrid, List } from "lucide-react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { Button } from "../../ui/Button";

export type FileRange = "all" | "today" | "week" | "month";
export type FileFilter = {
  kind: string;
  bot: number | null;
  range: FileRange;
  q: string;
};
export type FileLayout = "grid" | "list";

export const NO_FILE_FILTER: FileFilter = {
  kind: "all",
  bot: null,
  range: "all",
  q: "",
};
export const KINDS = [
  "image",
  "doc",
  "sheet",
  "code",
  "media",
  "other",
] as const;

/** Kind, Bot, date, a word in the name, and grid or list. */
export function FileFilters({
  bots,
  value,
  onChange,
  layout,
  onLayout,
}: {
  bots: Bot[];
  value: FileFilter;
  onChange: (f: FileFilter) => void;
  layout: FileLayout;
  onLayout: (l: FileLayout) => void;
}) {
  const t = useT();
  const set = (patch: Partial<FileFilter>) => onChange({ ...value, ...patch });
  return (
    <search className="pg-filters">
      <select
        className="pg-field"
        aria-label={t("outputs.filter.kind")}
        value={value.kind}
        onChange={(e) => set({ kind: e.target.value })}
      >
        <option value="all">{t("outputs.filter.allKinds")}</option>
        {KINDS.map((k) => (
          <option key={k} value={k}>
            {t(`outputs.kind.${k}`)}
          </option>
        ))}
      </select>
      <select
        className="pg-field"
        aria-label={t("outputs.filter.bot")}
        value={value.bot ?? ""}
        onChange={(e) =>
          set({ bot: e.target.value ? Number(e.target.value) : null })
        }
      >
        <option value="">{t("outputs.filter.allBots")}</option>
        {bots
          .filter((b) => b.kind === "bot")
          .map((b) => (
            <option key={b.id} value={b.id}>
              {b.name}
            </option>
          ))}
      </select>
      <select
        className="pg-field"
        aria-label={t("outputs.filter.date")}
        value={value.range}
        onChange={(e) => set({ range: e.target.value as FileRange })}
      >
        <option value="all">{t("outputs.filter.anyDate")}</option>
        <option value="today">{t("outputs.filter.today")}</option>
        <option value="week">{t("outputs.filter.week")}</option>
        <option value="month">{t("outputs.filter.month")}</option>
      </select>
      <input
        type="search"
        className="pg-field pg-search"
        aria-label={t("outputs.filter.search")}
        placeholder={t("outputs.filter.search")}
        value={value.q}
        onChange={(e) => set({ q: e.target.value })}
      />
      <Button
        variant={layout === "grid" ? "primary" : "secondary"}
        size="sm"
        aria-label={t("outputs.layout.grid")}
        aria-pressed={layout === "grid"}
        onClick={() => onLayout("grid")}
      >
        <LayoutGrid size={14} />
      </Button>
      <Button
        variant={layout === "list" ? "primary" : "secondary"}
        size="sm"
        aria-label={t("outputs.layout.list")}
        aria-pressed={layout === "list"}
        onClick={() => onLayout("list")}
      >
        <List size={14} />
      </Button>
    </search>
  );
}
