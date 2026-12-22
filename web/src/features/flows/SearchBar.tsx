import { Search } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Graph } from "../../lib/api/flows";
import { isEnter, isEscape } from "../../lib/ime";
import { IconButton } from "../../ui/IconButton";
import { SearchField } from "../../ui/SearchField";
import { usePopover } from "../../ui/usePopover";
import type { BotName } from "./cardText";
import { findAll, type Match } from "./search";

/**
 * The toolbar's 搜尋: words of the cards and notes; Enter goes to the next
 * match (shown as 1/n), which the canvas centres and selects (FR-wf-1).
 */
export function SearchBar({
  graph,
  bots,
  show,
}: {
  graph: Graph;
  bots: BotName[];
  show: (m: Match | null, all: Match[]) => void;
}) {
  const t = useT();
  const pop = usePopover<HTMLDivElement>({ side: "above", align: "start" });
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const all = findAll(graph, q, bots);
  const go = (i: number) => {
    setAt(i);
    show(all[i] ?? null, all);
  };
  const toggle = () => {
    if (pop.open) show(null, []);
    pop.setOpen(!pop.open);
  };
  return (
    <div ref={pop.ref} className="fl-search">
      <IconButton
        icon={Search}
        label={t("flows.search")}
        aria-pressed={pop.open}
        onClick={toggle}
      />
      {pop.open ? (
        <search className="fl-search-pop fl-float" ref={pop.popRef}>
          <SearchField
            label={t("flows.search")}
            placeholder={t("flows.searchPlaceholder")}
            value={q}
            autoFocus
            onChange={(v) => {
              setQ(v);
              const found = findAll(graph, v, bots);
              setAt(0);
              show(found[0] ?? null, found);
            }}
            onKeyDown={(e) => {
              if (isEnter(e) && all.length) go((at + 1) % all.length);
              if (isEscape(e)) toggle();
            }}
          />
          <span className="fl-search-count sub">
            {q.trim()
              ? all.length
                ? t("flows.searchCount", { at: at + 1, n: all.length })
                : t("flows.searchNone")
              : ""}
          </span>
        </search>
      ) : null}
    </div>
  );
}
