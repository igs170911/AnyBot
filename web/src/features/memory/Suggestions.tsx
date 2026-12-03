import { GitMerge, Hash } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import {
  type Suggestions as Found,
  type MemorySide,
  memoryApi,
} from "../../lib/memoryApi";
import { Disclosure } from "../../ui/Disclosure";
import { ListRow } from "../../ui/ListRow";
import { RowActions } from "../../ui/RowActions";
import { saving } from "../../ui/toastStore";

/**
 * 「整理建議」: notes that look alike (merge them, keeping the newer, or keep both
 * and never suggest the pair again) and notes not brought in for half a year.
 * Nothing is done until a button is pressed (FR-mem-34).
 */
export function Suggestions({
  changed,
  where,
}: {
  changed: () => void;
  where: MemorySide;
}) {
  useT();
  const [found, setFound] = useState<Found | null>(null);
  const load = useCallback(
    () =>
      void memoryApi.suggestions(where).then(setFound, () => setFound(null)),
    [where],
  );
  useEffect(load, [load]);
  const done = () => {
    load();
    changed();
  };
  const count = (found?.similar.length ?? 0) + (found?.idle.length ?? 0);
  if (!found || count === 0) return null;
  return (
    <Disclosure title={t("memory.suggest.title", { n: count })}>
      {found.similar.map(({ a, b }) => (
        <ListRow
          key={`${a.id}-${b.id}`}
          icon={GitMerge}
          title={`${a.title} ⇄ ${b.title}`}
          meta={[t("memory.suggest.similar")]}
          actions={
            <RowActions
              primary={{
                icon: GitMerge,
                label: `${t("memory.suggest.merge")}（${t("memory.suggest.mergeHint")}）`,
                onClick: () =>
                  void saving(() => memoryApi.merge(b.id, a.id)).then(done),
              }}
              items={[
                {
                  icon: Hash,
                  label: t("memory.suggest.keepBoth"),
                  onSelect: () =>
                    void saving(() => memoryApi.keepBoth(a.id, b.id)).then(
                      done,
                    ),
                },
              ]}
            />
          }
        />
      ))}
      {found.idle.map((n) => (
        <ListRow
          key={n.id}
          icon={Hash}
          title={n.title}
          meta={[t("memory.suggest.idle")]}
          href={`#/memory/${n.id}`}
        />
      ))}
    </Disclosure>
  );
}
