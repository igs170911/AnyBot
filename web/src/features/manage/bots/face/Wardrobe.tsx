import { Ban, Eye, EyeOff, Plus } from "lucide-react";
import { BotFace } from "../../../../avatar/BotFace";
import { type FaceData, type Worn, wornOf } from "../../../../avatar/face";
import type { Category } from "../../../../avatar/faces";
import {
  ITEMS,
  itemDef,
  SLOT_LABEL,
  SLOTS,
  type Slot,
} from "../../../../avatar/items";
import { MANNEQUIN, VARIANTS } from "../../../../avatar/variants";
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
  const worn = wornOf(face);
  return (
    <div className="fe-worn" role="toolbar" aria-label="穿搭">
      {SLOTS.map((s) => {
        const w = worn[s];
        const name = w ? itemDef(w.item)?.label : undefined;
        return (
          <div
            key={s}
            className={`fe-chip${s === slot ? " on" : ""}${w ? "" : " vacant"}`}
          >
            <button
              type="button"
              className="fe-chip-main"
              aria-label={`${SLOT_LABEL[s]}${name ? ` ${name}` : " 加配件"}`}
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
                {SLOT_LABEL[s]}
                <small> {name ?? "加配件"}</small>
              </span>
            </button>
            {w && (
              <button
                type="button"
                className="fe-eye"
                aria-label={`${w.hide ? "顯示" : "隱藏"}${SLOT_LABEL[s]}的配件`}
                aria-pressed={!w.hide}
                onClick={() => patch(s, { ...w, hide: !w.hide })}
              >
                {w.hide ? <EyeOff size={14} /> : <Eye size={14} />}
              </button>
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
  const cur = wornOf(face)[slot];
  const items = ITEMS.filter((i) => i.slot === slot);
  const variants = VARIANTS[slot];
  // keep the colour and opacity already chosen when switching items of a slot
  const keep = cur ? { a: cur.a, hide: undefined } : {};
  return (
    <>
      <Section
        title={SLOT_LABEL[slot]}
        locked={locked.has("wear")}
        toggleLock={() => toggleLock("wear")}
      />
      <div className="fe-grid">
        <Tile
          none
          on={!cur}
          label={`${SLOT_LABEL[slot]} 不戴`}
          name="不戴"
          pick={() => patch(slot, null)}
        >
          <Ban size={20} />
        </Tile>
        {items.map((it) => (
          <Tile
            key={it.id}
            on={cur?.item === it.id && !cur.c1}
            label={`配件 ${it.label}`}
            name={it.label}
            pick={() => patch(slot, { item: it.id, ...keep })}
          >
            <Thumb slot={slot} w={{ item: it.id }} scale={2.6} />
          </Tile>
        ))}
      </div>
      <Section title={`更多${SLOT_LABEL[slot]}`} />
      <div className="fe-grid">
        {variants.map(([item, c1, c2, name]) => {
          const w: Worn = { item, c1, ...(c2 && { c2 }) };
          return (
            <Tile
              key={name}
              on={cur?.item === item && cur.c1 === c1}
              label={`配件 ${name}`}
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
