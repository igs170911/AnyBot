import { Waypoints } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { getLang, useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import { type MapData, memoryApi } from "../../../lib/memoryApi";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FilterBar } from "../../../ui/FilterBar";
import { Page } from "../../../ui/Page";
import { SearchField } from "../../../ui/SearchField";
import { Select } from "../../../ui/Select";
import { Skeleton } from "../../../ui/Skeleton";
import { Slider } from "../../../ui/Slider";
import { Toggle } from "../../../ui/Toggle";
import { MapCanvas, type MapPoint } from "./MapCanvas";
import { mapGraph, visible } from "./mapGraph";
import { savedPlaces, useLayout } from "./useLayout";
import "../memory.css";

/**
 * 記憶地圖 (FR-mem-35～39), a full-window tool: every note a point (colour by
 * kind, size by how much it holds and is used), links solid, notes alike in
 * meaning dashed; filters, a search that lights points up, `lit` (what a reply
 * used) lit up from the start, and a timeline to watch the memory grow.
 */
export function MapPage({ lit }: { lit: number[] }) {
  const t = useT();
  const [bots, setBots] = useState<Bot[]>([]);
  const [bot, setBot] = useState("all");
  const [kind, setKind] = useState("all");
  const [dashed, setDashed] = useState(true);
  const [floor, setFloor] = useState(60);
  const [until, setUntil] = useState(100);
  const [q, setQ] = useState("");
  const [found, setFound] = useState<Set<number>>(new Set());
  const [data, setData] = useState<MapData | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    api
      .bots()
      .then((all) => setBots(all.filter((b) => b.kind === "bot")))
      .catch(() => {});
  }, []);
  const load = useCallback(() => {
    setFailed(false);
    memoryApi
      .map(bot === "all" ? undefined : Number(bot))
      .then(setData)
      .catch(() => setFailed(true));
  }, [bot]);
  useEffect(load, [load]);
  useEffect(() => {
    const word = q.trim();
    if (!word) {
      setFound(new Set());
      return;
    }
    memoryApi
      .search(word, bot === "all" ? undefined : Number(bot))
      .then((r) => setFound(new Set(r.notes.map((n) => n.id))))
      .catch(() => setFound(new Set()));
  }, [q, bot]);
  const graph = useMemo(
    () => (data ? mapGraph(data, savedPlaces()) : null),
    [data],
  );
  const xy = useLayout(graph?.job ?? null);
  const span = useMemo(() => {
    const times = data?.nodes.map((n) => n.created_ms) ?? [];
    return times.length ? [Math.min(...times), Math.max(...times)] : [0, 0];
  }, [data]);
  const cutoff =
    (span[0] ?? 0) + (((span[1] ?? 0) - (span[0] ?? 0)) * until) / 100;
  const points: MapPoint[] = useMemo(
    () => (data && graph ? visible(data, graph.points, kind, cutoff) : []),
    [data, graph, kind, cutoff],
  );
  const lights = useMemo(() => new Set([...lit, ...found]), [lit, found]);
  const dashedPairs = useMemo(
    () =>
      dashed && graph
        ? graph.similar
            .filter((s) => s[2] * 100 >= floor)
            .map(([a, b]) => [a, b] as [number, number])
        : [],
    [dashed, graph, floor],
  );
  const when = new Date(cutoff || Date.now()).toLocaleDateString(getLang());
  return (
    <Page
      kind="full"
      title={t("memory.map.title")}
      back={{ label: t("memory.note.back"), href: "#/memory" }}
    >
      <FilterBar
        selects={
          <>
            <Select
              label={t("memory.side.bot")}
              value={bot}
              onChange={setBot}
              options={[
                { value: "all", label: t("memory.map.allBots") },
                ...bots.map((b) => ({ value: String(b.id), label: b.name })),
              ]}
            />
            <Select
              label={t("memory.list.kind")}
              value={kind}
              onChange={setKind}
              options={[
                { value: "all", label: t("memory.list.allKinds") },
                ...(["person", "project", "topic", "journal"] as const).map(
                  (k) => ({
                    value: k,
                    label: t(`memory.kind.${k}`),
                  }),
                ),
              ]}
            />
          </>
        }
        search={
          <SearchField
            label={t("memory.map.search")}
            value={q}
            onChange={setQ}
          />
        }
      />
      <div className="mem-map-tools">
        <Toggle
          label={t("memory.map.dashed")}
          on={dashed}
          onChange={setDashed}
        />
        <span className="sub">
          {t("memory.map.threshold", { n: (floor / 100).toFixed(2) })}
        </span>
        <Slider
          aria-label={t("memory.map.threshold", {
            n: (floor / 100).toFixed(2),
          })}
          min={30}
          max={95}
          step={5}
          value={floor}
          disabled={!dashed}
          onChange={(e) => setFloor(Number(e.target.value))}
        />
        {lights.size > 0 ? (
          <span className="sub">{t("memory.map.lit", { n: lights.size })}</span>
        ) : null}
      </div>
      {failed ? (
        <ErrorNote text={t("memory.map.loadFailed")} retry={load} />
      ) : data === null || (graph && !xy && data.nodes.length > 0) ? (
        <Skeleton rows={6} />
      ) : data.nodes.length === 0 ? (
        <EmptyState icon={Waypoints} text={t("memory.map.empty")} />
      ) : xy && graph ? (
        <MapCanvas
          points={points}
          xy={xy}
          links={graph.links}
          dashed={dashedPairs}
          lit={lights}
          label={t("memory.map.label")}
          onOpen={(id) => {
            location.hash = `#/memory/${id}`;
          }}
        />
      ) : null}
      <div className="mem-map-tools">
        <span className="sub">{t("memory.map.timeline", { when })}</span>
        <Slider
          aria-label={t("memory.map.timeline", { when })}
          min={0}
          max={100}
          value={until}
          onChange={(e) => setUntil(Number(e.target.value))}
        />
      </div>
      <p className="sub mem-stats">{t("memory.map.legend")}</p>
    </Page>
  );
}
