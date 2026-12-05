import { Minus, Plus, Scan } from "lucide-react";
import { useT } from "../../i18n";
import { IconButton } from "../../ui/IconButton";

/** Bottom left: 「－ 百分比 ＋ 符合畫面」 (FR-wf-1). */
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
    <div className="fl-zoom fl-float">
      <IconButton
        icon={Minus}
        label={t("flows.zoomOut")}
        onClick={() => zoom(1 / 1.2)}
      />
      <span className="fl-zoom-pct" title={t("flows.zoom")}>
        {Math.round(z * 100)}%
      </span>
      <IconButton
        icon={Plus}
        label={t("flows.zoomIn")}
        onClick={() => zoom(1.2)}
      />
      <IconButton icon={Scan} label={t("flows.fit")} onClick={fit} />
    </div>
  );
}
