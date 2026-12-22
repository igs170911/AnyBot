import { SlidersHorizontal } from "lucide-react";
import type { ReactNode } from "react";
import { getLang, useT } from "../../../i18n";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { MENU } from "../../../ui/Menu";
import { Slider } from "../../../ui/Slider";
import { Toggle } from "../../../ui/Toggle";
import { usePopover } from "../../../ui/usePopover";

/** What the map draws besides the notes, and up to when. */
export type Show = {
  /** Every line between notes alike in meaning, not only the open one's. */
  alike: boolean;
  /** Per cent alike a dashed line needs. */
  floor: number;
  /** Per cent of the time since the first note; 100: now. */
  until: number;
};
export const SHOW: Show = { alike: false, floor: 60, until: 100 };

/** 「顯示設定」: the seldom used sliders, folded away. */
export function MapShow({
  show,
  set,
  cutoff,
  children,
}: {
  show: Show;
  set: (s: Show) => void;
  cutoff: number;
  /** More settings on top (on a phone: which Bot). */
  children?: ReactNode;
}) {
  const t = useT();
  const pop = usePopover();
  const when = new Date(cutoff).toLocaleDateString(getLang());
  const floor = t("memory.map.threshold", { n: show.floor });
  const until = t("memory.map.timeline", { when });
  return (
    <div ref={pop.ref}>
      <IconButton
        icon={SlidersHorizontal}
        label={t("memory.map.show")}
        aria-expanded={pop.open}
        onClick={() => pop.setOpen(!pop.open)}
      />
      {pop.open ? (
        <div
          ref={pop.popRef}
          role="dialog"
          aria-label={t("memory.map.show")}
          className={`${MENU} mem-map-show`}
        >
          {children}
          <FieldRow label={t("memory.map.dashed")}>
            <Toggle
              label={t("memory.map.dashed")}
              on={show.alike}
              onChange={(alike) => set({ ...show, alike })}
            />
          </FieldRow>
          <FieldRow label={floor} stacked>
            <Slider
              aria-label={floor}
              min={30}
              max={95}
              step={5}
              value={show.floor}
              onChange={(e) => set({ ...show, floor: Number(e.target.value) })}
            />
          </FieldRow>
          <FieldRow label={until} stacked>
            <Slider
              aria-label={until}
              min={0}
              max={100}
              value={show.until}
              onChange={(e) => set({ ...show, until: Number(e.target.value) })}
            />
          </FieldRow>
        </div>
      ) : null}
    </div>
  );
}
