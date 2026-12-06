import { Plus } from "lucide-react";
import { useState } from "react";
import { t as tr, useT } from "../../i18n";
import type { CardType } from "../../lib/api/flows";
import { isEnter } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { SearchField } from "../../ui/SearchField";
import { usePopover } from "../../ui/usePopover";
import { KIND_ICON } from "./cardText";
import {
  TRIGGER_ICON,
  TRIGGERS,
  type TriggerOn,
  triggerName,
} from "./triggers";

/** One line of the panel: a kind of card, or (in the trigger group) a kind of start. */
export type PaletteItem = { kind: CardType; on?: TriggerOn };

/**
 * The four groups of 「＋ 新增節點」 (FR-wf-3). The trigger group holds the
 * kinds of start a workflow can have (`TRIGGERS`); picking one changes the
 * one trigger.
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

/** The name a palette line shows: a trigger line is its kind of start. */
export function paletteName(item: PaletteItem): string {
  return item.kind === "trigger"
    ? triggerName(item.on)
    : tr(`flows.kind.${item.kind}`);
}

const itemsOf = (kinds: CardType[]): PaletteItem[] =>
  kinds.flatMap((kind): PaletteItem[] =>
    kind === "trigger" ? TRIGGERS.map((on) => ({ kind, on })) : [{ kind }],
  );

/** The groups and lines a search leaves (by name or group name). */
export function paletteMatch(
  q: string,
  name: (i: PaletteItem) => string,
  group: (g: string) => string,
) {
  const needle = q.trim().toLowerCase();
  return GROUPS.map((g) => ({
    id: g.id,
    items: itemsOf(g.kinds).filter(
      (i) =>
        !needle ||
        name(i).toLowerCase().includes(needle) ||
        group(g.id).toLowerCase().includes(needle),
    ),
  })).filter((g) => g.items.length > 0);
}

/** 「＋ 新增節點」 and its searchable panel. */
export function NodePalette({
  add,
}: {
  add: (kind: CardType, on?: TriggerOn) => void;
}) {
  const t = useT();
  const pop = usePopover<HTMLDivElement>({ side: "above", align: "end" });
  const [q, setQ] = useState("");
  const name = paletteName;
  const groups = paletteMatch(q, name, (g) =>
    t(`flows.group.${g}` as "flows.group.flow"),
  );
  const pick = (i: PaletteItem) => {
    pop.setOpen(false);
    setQ("");
    add(i.kind, i.on);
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
              const first = groups[0]?.items[0];
              if (isEnter(e) && first) pick(first);
            }}
          />
          {groups.map((g) => (
            <section key={g.id} className="fl-palette-group">
              <h3>{t(`flows.group.${g.id}`)}</h3>
              <div className="fl-palette-grid">
                {g.items.map((i) => {
                  const Icon = i.on ? TRIGGER_ICON[i.on] : KIND_ICON[i.kind];
                  return (
                    <Button
                      key={`${i.kind}-${i.on ?? ""}`}
                      className="fl-palette-item"
                      onClick={() => pick(i)}
                    >
                      <Icon size={16} aria-hidden="true" />
                      {name(i)}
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
