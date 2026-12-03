import { LayoutGrid, List } from "lucide-react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { FilterBar } from "../../ui/FilterBar";
import { IconButton } from "../../ui/IconButton";
import { SearchField } from "../../ui/SearchField";
import { Select } from "../../ui/Select";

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
  const bot = bots.filter((b) => b.kind === "bot");
  return (
    <FilterBar
      selects={
        <>
          <Select
            label={t("outputs.filter.kind")}
            value={value.kind}
            onChange={(kind) => set({ kind })}
            options={[
              { value: "all", label: t("outputs.filter.allKinds") },
              ...KINDS.map((k) => ({
                value: k,
                label: t(`outputs.kind.${k}`),
              })),
            ]}
          />
          <Select
            label={t("outputs.filter.bot")}
            value={value.bot === null ? "" : String(value.bot)}
            onChange={(v) => set({ bot: v ? Number(v) : null })}
            options={[
              { value: "", label: t("outputs.filter.allBots") },
              ...bot.map((b) => ({ value: String(b.id), label: b.name })),
            ]}
          />
          <Select<FileRange>
            label={t("outputs.filter.date")}
            value={value.range}
            onChange={(range) => set({ range })}
            options={[
              { value: "all", label: t("outputs.filter.anyDate") },
              { value: "today", label: t("outputs.filter.today") },
              { value: "week", label: t("outputs.filter.week") },
              { value: "month", label: t("outputs.filter.month") },
            ]}
          />
        </>
      }
      search={
        <SearchField
          label={t("outputs.filter.search")}
          value={value.q}
          onChange={(q) => set({ q })}
        />
      }
      tools={
        <>
          <IconButton
            icon={LayoutGrid}
            label={t("outputs.layout.grid")}
            aria-pressed={layout === "grid"}
            onClick={() => onLayout("grid")}
          />
          <IconButton
            icon={List}
            label={t("outputs.layout.list")}
            aria-pressed={layout === "list"}
            onClick={() => onLayout("list")}
          />
        </>
      }
    />
  );
}
