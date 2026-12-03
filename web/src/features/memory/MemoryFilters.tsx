import { useT } from "../../i18n";
import type { MemoryFilter } from "../../lib/memoryApi";
import { Select } from "../../ui/Select";

const KINDS = ["person", "project", "topic", "journal"] as const;

/** The four filters of the memory page: kind, scope, who wrote it, and which ones to show. */
export function MemoryFilters({
  value,
  onChange,
}: {
  value: MemoryFilter;
  onChange: (f: MemoryFilter) => void;
}) {
  const t = useT();
  const set = (patch: Partial<MemoryFilter>) =>
    onChange({ ...value, ...patch });
  return (
    <>
      <Select
        label={t("memory.list.kind")}
        value={value.kind}
        onChange={(kind) => set({ kind })}
        options={[
          { value: "all", label: t("memory.list.allKinds") },
          ...KINDS.map((k) => ({ value: k, label: t(`memory.kind.${k}`) })),
        ]}
      />
      <Select
        label={t("memory.list.scopeLabel")}
        value={value.scope}
        onChange={(scope) => set({ scope })}
        options={[
          { value: "any", label: t("memory.list.allScopes") },
          { value: "bot", label: t("memory.scope.bot") },
          { value: "all", label: t("memory.scope.all") },
        ]}
      />
      <Select
        label={t("memory.list.byLabel")}
        value={value.by}
        onChange={(by) => set({ by })}
        options={[
          { value: "all", label: t("memory.list.allBy") },
          { value: "user", label: t("memory.by.user") },
          { value: "bot", label: t("memory.by.bot") },
        ]}
      />
      <Select
        label={t("memory.list.showLabel")}
        value={value.show}
        onChange={(show) => set({ show })}
        options={[
          { value: "all", label: t("memory.list.show.all") },
          { value: "pinned", label: t("memory.list.show.pinned") },
          { value: "deleted", label: t("memory.list.show.deleted") },
        ]}
      />
    </>
  );
}
