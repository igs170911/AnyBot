/** A chart drawn by ECharts: hover for numbers, click the legend, zoom, save. */
import {
  BarChart,
  FunnelChart,
  GaugeChart,
  HeatmapChart,
  LineChart,
  PieChart,
  RadarChart,
  ScatterChart,
} from "echarts/charts";
import {
  DatasetComponent,
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  MarkPointComponent,
  RadarComponent,
  TitleComponent,
  TooltipComponent,
  VisualMapComponent,
} from "echarts/components";
import { type EChartsType, init, use } from "echarts/core";
import { LabelLayout } from "echarts/features";
import { CanvasRenderer } from "echarts/renderers";
import { useEffect, useMemo, useRef, useState } from "react";
import { liftTitle } from "./chartDress";
import { ChartError, chartOption, type Option } from "./chartOption";
import { DiagramFailed } from "./Failed";
import { DiagramFrame } from "./Frame";
import { canvasHeight, isPhone } from "./size";
import { cssVar, echartsTheme, useThemeName } from "./tokens";

use([
  BarChart,
  FunnelChart,
  GaugeChart,
  HeatmapChart,
  LineChart,
  PieChart,
  RadarChart,
  ScatterChart,
  DatasetComponent,
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  MarkPointComponent,
  RadarComponent,
  TitleComponent,
  TooltipComponent,
  VisualMapComponent,
  LabelLayout,
  CanvasRenderer,
]);

/** Series types bundled here; anything else is reported instead of drawing nothing. */
export const SERIES = new Set([
  "bar",
  "funnel",
  "gauge",
  "heatmap",
  "line",
  "pie",
  "radar",
  "scatter",
]);

/** The option, or the reason it cannot be drawn. */
export function readChart(
  lang: string,
  code: string,
): { option: Option } | { error: string } {
  try {
    const option = chartOption(lang, code);
    const series = ([] as Option[]).concat(option.series as Option[]);
    const odd = series.find((s) => !SERIES.has(String(s?.type)));
    if (odd) throw new ChartError(`series.type: ${String(odd?.type)}`);
    return { option };
  } catch (e) {
    return { error: (e as Error).message };
  }
}

function ChartCanvas(props: {
  option: Option;
  full: boolean;
  chart: { current: EChartsType | null };
  onError: (why: string) => void;
}) {
  const { option, full, chart, onError } = props;
  const box = useRef<HTMLDivElement>(null);
  const theme = useThemeName();
  // a theme change draws the chart again with the new token colours
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const c = init(el, echartsTheme(theme), { renderer: "canvas" });
    chart.current = c;
    try {
      c.setOption(option, true);
    } catch (e) {
      onError((e as Error).message);
    }
    const ro = new ResizeObserver(() => {
      if (el.clientWidth) c.resize();
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
      c.dispose();
      chart.current = null;
    };
  }, [option, theme, chart, onError]);
  return <div ref={box} className="md-chart" data-full={full || undefined} />;
}

/** A ```chart block (ECharts option JSON), or a mermaid pie / xychart. */
export default function EChart(props: { code: string; lang: string }) {
  const { code, lang } = props;
  const read = useMemo(() => readChart(lang, code), [code, lang]);
  const shown = useMemo(
    () => ("option" in read ? liftTitle(read.option) : undefined),
    [read],
  );
  const [failed, setFailed] = useState<string>();
  const chart = useRef<EChartsType | null>(null);
  if ("error" in read || !shown || failed)
    return (
      <DiagramFailed
        code={code}
        lang={lang}
        why={"error" in read ? read.error : failed}
      />
    );
  const save = () => {
    const live = chart.current;
    if (!live) return;
    // the title sits in the card's bar on screen; the picture needs it drawn
    live.setOption({ ...read.option, animation: false }, true);
    const url = live.getDataURL({
      type: "png",
      pixelRatio: 2,
      backgroundColor: cssVar("--card"),
    });
    live.setOption(shown.option, true);
    if (!url) return;
    const a = document.createElement("a");
    a.href = url;
    a.download = "chart.png";
    a.click();
  };
  return (
    <DiagramFrame
      kind="chart"
      code={code}
      lang={lang}
      label={shown.label}
      height={canvasHeight(isPhone() ? 260 : 300)}
      tools={{ save }}
    >
      {(full) => (
        <ChartCanvas
          option={shown.option}
          full={full}
          chart={chart}
          onError={setFailed}
        />
      )}
    </DiagramFrame>
  );
}
