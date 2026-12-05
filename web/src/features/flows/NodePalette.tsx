import { Plus } from "lucide-react";
import { useState } from "react";
import { t as tr, useT } from "../../i18n";
import type { CardType } from "../../lib/api/flows";
import { Button } from "../../ui/Button";
import { SearchField } from "../../ui/SearchField";
import { usePopover } from "../../ui/usePopover";
import { KIND_ICON } from "./cardText";

/**
 * The four groups of 「＋ 新增節點」 (FR-wf-3). The trigger group holds the
 * kinds of start a workflow can have; picking one changes the one trigger
 * (定時 and Webhook join it with #130 and #133).
 */
export const GROUPS: {
  id: "trigger" | "input" | "step" | "flow";
  kinds: CardType[];
}[] = [
  { id: "trigger", kinds: ["trigger"] },
  { id: "input", kinds: ["prompt", "material"] },
  { id: "step", kinds: ["bot", "model"] },
  { id: "flow", kinds: ["check", "approve", "output"] },
];

/** The name a palette line shows: the trigger line is the kind of start. */
export function paletteName(kind: CardType): string {
  return kind === "trigger" ? tr("flows.manual") : tr(`flows.kind.${kind}`);
}

/** The groups and kinds a search leaves (by name or group name). */
export function paletteMatch(
  q: string,
  name: (k: CardType) => string,
  group: (g: string) => string,
) {
  const needle = q.trim().toLowerCase();
  return GROUPS.map((g) => ({
    ...g,
    kinds: g.kinds.filter(
      (k) =>
        !needle ||
        name(k).toLowerCase().includes(needle) ||
        group(g.id).toLowerCase().includes(needle),
    ),
  })).filter((g) => g.kinds.length > 0);
}

/** 「＋ 新增節點」 and its searchable panel. */
export function NodePalette({ add }: { add: (kind: CardType) => void }) {
  const t = useT();
  const pop = usePopover<HTMLDivElement>({ side: "above", align: "end" });
  const [q, setQ] = useState("");
  const name = paletteName;
  const groups = paletteMatch(q, name, (g) =>
    t(`flows.group.${g}` as "flows.group.flow"),
  );
  const pick = (k: CardType) => {
    pop.setOpen(false);
    setQ("");
    add(k);
  };
  return (
    <div ref={pop.ref} className="fl-add">
      <Button
        aria-haspopup="dialog"
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      >
        <Plus size={16} aria-hidden="true" />
        {t("flows.addNode")}
      </Button>
      {pop.open ? (
        <div
          className="fl-palette fl-float"
          ref={pop.popRef}
          role="dialog"
          aria-label={t("flows.addNode")}
        >
          <SearchField
            label={t("flows.findNode")}
            value={q}
            onChange={setQ}
            autoFocus
            onKeyDown={(e) => {
              const first = groups[0]?.kinds[0];
              if (e.key === "Enter" && first) pick(first);
            }}
          />
          {groups.map((g) => (
            <section key={g.id} className="fl-palette-group">
              <h3>{t(`flows.group.${g.id}`)}</h3>
              <div className="fl-palette-grid">
                {g.kinds.map((k) => {
                  const Icon = KIND_ICON[k];
                  return (
                    <Button
                      key={k}
                      className="fl-palette-item"
                      onClick={() => pick(k)}
                    >
                      <Icon size={16} aria-hidden="true" />
                      {name(k)}
                    </Button>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      ) : null}
    </div>
  );
}
