import { Waypoints } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import { type MapData, memoryApi } from "../../../lib/memoryApi";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FilterBar } from "../../../ui/FilterBar";
import { Page } from "../../../ui/Page";
import { SearchField } from "../../../ui/SearchField";
import { Select } from "../../../ui/Select";
import { Skeleton } from "../../../ui/Skeleton";
import { ToggleTags } from "../../../ui/ToggleTags";
import { useMedia } from "../../../ui/useMedia";
import { KIND_VARS } from "./draw";
import { KINDS } from "./groups";
import { MapCanvas } from "./MapCanvas";
import { NoteList, NotePeek } from "./MapPanel";
import { MapShow, SHOW } from "./MapShow";
import { chart, counts, FIRST_KINDS, sceneOf } from "./scene";
import { savedMap, saveMap } from "./view";
import "../memory.css";

/** Typing stops this long before the search goes out. */
const TYPING_MS = 200;

/** The ids of the notes `q` finds, or null when nothing is searched. */
function useFound(q: string, bot: number | undefined): number[] | null {
  const [found, setFound] = useState<number[] | null>(null);
  useEffect(() => {
    const word = q.trim();
    if (!word) return setFound(null);
    let live = true;
    const wait = setTimeout(() => {
      memoryApi
        .search(word, bot)
        .then((r) => r.notes.map((n) => n.id))
        .catch(() => [])
        .then((ids) => live && setFound(ids));
    }, TYPING_MS);
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [q, bot]);
  return found;
}

/**
 * 記憶地圖 (FR-mem-35～39), a full-window tool: every note a point (colour by
 * kind, size by how much it holds and is used) in the group of the project or
 * person it belongs to. Press one to read it beside the map with its lines; a
 * search, or `lit` (what a reply used), lights notes up and lists them. Left
 * and opened again, it is as it was.
 */
export function MapPage({ lit }: { lit: number[] }) {
  const t = useT();
  const phone = useMedia("(max-width: 640px)");
  // coming from a reply, only what it used matters: not where the map was left
  const [last] = useState(() => (lit.length > 0 ? {} : savedMap()));
  const [bots, setBots] = useState<Bot[]>([]);
  const [bot, setBot] = useState(last.bot ?? "all");
  const [kinds, setKinds] = useState(last.kinds ?? FIRST_KINDS);
  const [open, setOpen] = useState<number | null>(last.open ?? null);
  const [show, setShow] = useState(SHOW);
  const [used, setUsed] = useState(lit);
  const [q, setQ] = useState("");
  const [data, setData] = useState<MapData | null>(null);
  const [failed, setFailed] = useState(false);
  const who = bot === "all" ? undefined : Number(bot);
  const found = useFound(q, who);
  useEffect(() => {
    api
      .bots()
      .then((all) => setBots(all.filter((b) => b.kind === "bot")))
      .catch(() => {});
  }, []);
  const load = useCallback(() => {
    setFailed(false);
    memoryApi
      .map(who)
      .then(setData)
      .catch(() => setFailed(true));
  }, [who]);
  useEffect(load, [load]);
  const c = useMemo(
    () => (data ? chart(data, phone ? 0.6 : 1.7) : null),
    [data, phone],
  );
  const [from, to] = c?.span ?? [0, 0];
  const cutoff = from + ((to - from) * show.until) / 100;
  const lights = found ?? used;
  const scene = useMemo(
    () =>
      c &&
      sceneOf(c, {
        kinds,
        until: cutoff,
        alike: show.alike,
        floor: show.floor,
        lit: new Set(lights),
        open,
        restName: (k) => t(`memory.map.rest.${k}`),
      }),
    [c, kinds, cutoff, show, lights, open, t],
  );
  const node = data?.nodes.find((n) => n.id === open);
  const listed = found !== null || used.length > 0;
  const many = data ? counts(data) : null;
  const pick = (id: number | null) => {
    setOpen(id);
    if (lit.length === 0) saveMap({ open: id });
  };
  const whose = (
    <Select
      label={t("memory.side.bot")}
      value={bot}
      onChange={(b) => {
        setBot(b);
        pick(null);
        saveMap({ bot: b });
      }}
      options={[
        { value: "all", label: t("memory.map.allBots") },
        ...bots.map((b) => ({ value: String(b.id), label: b.name })),
      ]}
    />
  );
  return (
    <Page
      kind="full"
      title={t("memory.map.title")}
      back={{ label: t("memory.note.back"), href: "#/memory" }}
    >
      <FilterBar
        selects={phone ? undefined : whose}
        search={
          <SearchField
            label={t("memory.map.search")}
            value={q}
            onChange={(v) => {
              setQ(v);
              setOpen(null);
            }}
          />
        }
        tools={
          <MapShow show={show} set={setShow} cutoff={cutoff}>
            {phone ? whose : null}
          </MapShow>
        }
      />
      {failed ? (
        <ErrorNote text={t("memory.map.loadFailed")} retry={load} />
      ) : !scene || !data || !many ? (
        <Skeleton rows={6} />
      ) : data.nodes.length === 0 ? (
        <EmptyState icon={Waypoints} text={t("memory.map.empty")} />
      ) : (
        <>
          <ToggleTags
            label={t("memory.map.kinds")}
            value={kinds}
            options={KINDS.map((k) => ({
              value: k,
              label: t(`memory.kind.${k}`),
              color: KIND_VARS[k],
              count: many[k],
            }))}
            onChange={(k) => {
              setKinds(k);
              saveMap({ kinds: k });
            }}
          />
          <div className="mem-map">
            <MapCanvas
              scene={scene}
              label={t("memory.map.label")}
              onSelect={(i) => pick(scene.points[i]?.id ?? null)}
              start={last.view}
              onLeave={(view) => {
                if (lit.length === 0) saveMap({ view });
              }}
              refit={`${bot} ${kinds.join()} ${lights.join()} ${phone}`}
              cover={node || listed ? (phone ? "bottom" : "right") : null}
            />
            {node ? (
              <NotePeek
                isJournal={(id) =>
                  data.nodes.find((n) => n.id === id)?.kind === "journal"
                }
                node={node}
                onPick={pick}
                onClose={() => pick(null)}
              />
            ) : listed ? (
              <NoteList
                title={t("memory.map.lit", { n: lights.length })}
                notes={lights.flatMap(
                  (id) => data.nodes.find((n) => n.id === id) ?? [],
                )}
                onPick={pick}
                onClose={() => {
                  setQ("");
                  setUsed([]);
                }}
              />
            ) : null}
          </div>
        </>
      )}
    </Page>
  );
}
