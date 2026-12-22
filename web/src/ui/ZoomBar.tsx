import { Minus, Plus, Scan } from "lucide-react";
import { useT } from "../i18n";
import { IconButton } from "./IconButton";
import "./zoomBar.css";

/** 「－ 百分比 ＋ 看全部」 at the bottom left of a canvas or a map (FR-wf-1). */
export function ZoomBar({
  z,
  zoom,
  fit,
}: {
  z: number;
  zoom: (factor: number) => void;
  fit: () => void;
}) {
  const t = useT();
  return (
    <div className="ui-zoom">
      <IconButton
        icon={Minus}
        label={t("ui.zoom.out")}
        onClick={() => zoom(1 / 1.2)}
      />
      <span className="ui-zoom-pct" title={t("ui.zoom.now")}>
        {Math.round(z * 100)}%
      </span>
      <IconButton
        icon={Plus}
        label={t("ui.zoom.in")}
        onClick={() => zoom(1.2)}
      />
      <IconButton icon={Scan} label={t("ui.zoom.fit")} onClick={fit} />
    </div>
  );
}
