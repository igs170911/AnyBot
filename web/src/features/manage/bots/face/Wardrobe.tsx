import { Ban, Eye, EyeOff, Plus } from "lucide-react";
import { BotFace } from "../../../../avatar/BotFace";
import { type FaceData, type Worn, wornOf } from "../../../../avatar/face";
import type { Category } from "../../../../avatar/faces";
import { ITEMS, itemDef, SLOTS, type Slot } from "../../../../avatar/items";
import { itemLabel, slotLabel, variantLabel } from "../../../../avatar/names";
import { MANNEQUIN, VARIANTS } from "../../../../avatar/variants";
import { t, useT } from "../../../../i18n";
import { IconButton } from "../../../../ui/IconButton";
import { RowButton } from "../../../../ui/RowButton";
import { Section, Tile } from "./Tile";

/** The window of the canvas that shows the part of the face an item sits on. */
const VIEWS: Record<Slot, { x: number; y: number; w: number; h: number }> = {
  head: { x: 6, y: 4, w: 20, h: 20 },
  face: { x: 6, y: 9, w: 20, h: 20 },
  neck: { x: 6, y: 10, w: 20, h: 20 },
  hand: { x: 10, y: 10, w: 22, h: 22 },
  back: { x: 3, y: 6, w: 26, h: 26 },
};

function dummy(slot: Slot, w?: Worn): FaceData {
  return {
    shape: "squircle",
    accessory: null,
    color: MANNEQUIN,
    eyes: "dot",
    mouth: "smile",
    worn: w ? { [slot]: w } : {},
  };
}

const Thumb = ({ slot, w, scale }: { slot: Slot; w?: Worn; scale: number }) => (
  <BotFace face={dummy(slot, w)} scale={scale} view={VIEWS[slot]} />
);

/** One chip per slot: what is worn there, a switch to hide it, or 「加配件」. */
export function WornRow({
  face,
  slot,
  setSlot,
  patch,
}: {
  face: FaceData;
  slot: Slot;
  setSlot: (s: Slot) => void;
  patch: (slot: Slot, w: Worn | null) => void;
}) {
  useT();
  const worn = wornOf(face);
  return (
    <div className="fe-worn" role="toolbar" aria-label={t("face.wear.label")}>
      {SLOTS.map((s) => {
        const w = worn[s];
        const name = w
          ? itemDef(w.item)
            ? itemLabel(w.item)
            : undefined
          : undefined;
        return (
          <div
            key={s}
            className={`fe-chip${s === slot ? " on" : ""}${w ? "" : " vacant"}`}
          >
            <RowButton
              className="fe-chip-main"
              aria-label={
                name
                  ? t("face.wear.slotWith", { slot: slotLabel(s), name })
                  : t("face.wear.slotAdd", { slot: slotLabel(s) })
              }
              aria-pressed={s === slot}
              onClick={() => setSlot(s)}
            >
              <span className="fe-chip-th">
                {w ? (
                  <Thumb slot={s} w={{ ...w, hide: false }} scale={1.4} />
                ) : (
                  <Plus size={14} />
                )}
              </span>
              <span>
                {slotLabel(s)}
                <small> {name ?? t("face.wear.add")}</small>
              </span>
            </RowButton>
            {w && (
              <IconButton
                icon={w.hide ? EyeOff : Eye}
                className="fe-eye"
                label={t(w.hide ? "face.wear.show" : "face.wear.hide", {
                  slot: slotLabel(s),
                })}
                aria-pressed={!w.hide}
                onClick={() => patch(s, { ...w, hide: !w.hide })}
              />
            )}
          </div>
        );
      })}
    </div>
  );
}

/** The items of one slot, then colour variants. */
export function ItemGrid({
  face,
  slot,
  patch,
  locked,
  toggleLock,
}: {
  face: FaceData;
  slot: Slot;
  patch: (slot: Slot, w: Worn | null) => void;
  locked: ReadonlySet<Category>;
  toggleLock: (c: Category) => void;
}) {
  useT();
  const cur = wornOf(face)[slot];
  const items = ITEMS.filter((i) => i.slot === slot);
  const variants = VARIANTS[slot];
  // keep the colour and opacity already chosen when switching items of a slot
  const keep = cur ? { a: cur.a, hide: undefined } : {};
  return (
    <>
      <Section
        title={slotLabel(slot)}
        locked={locked.has("wear")}
        toggleLock={() => toggleLock("wear")}
      />
      <div className="fe-grid">
        <Tile
          none
          on={!cur}
          label={t("face.wear.none", { slot: slotLabel(slot) })}
          name={t("face.wear.noneName")}
          pick={() => patch(slot, null)}
        >
          <Ban size={20} />
        </Tile>
        {items.map((it) => (
          <Tile
            key={it.id}
            on={cur?.item === it.id && !cur.c1}
            label={t("face.wear.item", { name: itemLabel(it.id) })}
            name={itemLabel(it.id)}
            pick={() => patch(slot, { item: it.id, ...keep })}
          >
            <Thumb slot={slot} w={{ item: it.id }} scale={2.6} />
          </Tile>
        ))}
      </div>
      <Section title={t("face.wear.more", { slot: slotLabel(slot) })} />
      <div className="fe-grid">
        {variants.map(([item, c1, c2], i) => {
          const name = variantLabel(slot, i);
          const w: Worn = { item, c1, ...(c2 && { c2 }) };
          return (
            <Tile
              key={name}
              on={cur?.item === item && cur.c1 === c1}
              label={t("face.wear.item", { name })}
              name={name}
              pick={() => patch(slot, { ...w, ...keep })}
            >
              <Thumb slot={slot} w={w} scale={2.6} />
            </Tile>
          );
        })}
      </div>
    </>
  );
}
