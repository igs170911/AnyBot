import { CalendarClock, Plus } from "lucide-react";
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
 * (手動 or 定時; Webhook joins it with #133).
 */
export type PaletteKind = CardType | "schedule";

export const GROUPS: {
  id: "trigger" | "input" | "step" | "flow";
  kinds: PaletteKind[];
}[] = [
  { id: "trigger", kinds: ["trigger", "schedule"] },
  { id: "input", kinds: ["prompt", "material"] },
  { id: "step", kinds: ["bot", "model"] },
  { id: "flow", kinds: ["check", "approve", "output"] },
];

/** The name a palette line shows: the trigger line is the kind of start. */
export function paletteName(kind: PaletteKind): string {
  if (kind === "trigger") return tr("flows.manual");
  if (kind === "schedule") return tr("flows.scheduled");
  return tr(`flows.kind.${kind}`);
}

const paletteIcon = (k: PaletteKind) =>
  k === "schedule" ? CalendarClock : KIND_ICON[k];

/** The groups and kinds a search leaves (by name or group name). */
export function paletteMatch(
  q: string,
  name: (k: PaletteKind) => string,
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
export function NodePalette({ add }: { add: (kind: PaletteKind) => void }) {
  const t = useT();
  const pop = usePopover<HTMLDivElement>({ side: "above", align: "end" });
  const [q, setQ] = useState("");
  const name = paletteName;
  const groups = paletteMatch(q, name, (g) =>
    t(`flows.group.${g}` as "flows.group.flow"),
  );
  const pick = (k: PaletteKind) => {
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
                  const Icon = paletteIcon(k);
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
