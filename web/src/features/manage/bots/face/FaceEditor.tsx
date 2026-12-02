import {
  Bookmark,
  Dices,
  Palette,
  Shapes,
  Share2,
  Shirt,
  Smile,
  Sparkles,
  Undo2,
  X,
} from "lucide-react";
import { useRef, useState } from "react";
import {
  type ExprState,
  type FaceData,
  layered,
  normalizeFace,
  type Worn,
  wornOf,
} from "../../../../avatar/face";
import { type Category, randomFace } from "../../../../avatar/faces";
import { itemDef, type Slot } from "../../../../avatar/items";
import { PATTERN_COLOR, PATTERN_LABEL } from "../../../../avatar/patterns";
import { Button } from "../../../../ui/Button";
import { toast } from "../../../../ui/toastStore";
import { ColorCard } from "./ColorCard";
import { FaceStage } from "./FaceStage";
import {
  ColorPanel,
  ExprPanel,
  type PanelProps,
  PatternPanel,
  ShapePanel,
} from "./Panels";
import { addPreset } from "./presets";
import { SharePopover } from "./SharePopover";
import { ItemGrid, WornRow } from "./Wardrobe";
import "./face-editor.css";

type Tab = "shape" | "color" | "expr" | "wear" | "pattern";

const TABS: { id: Tab; label: string; icon: React.ReactNode }[] = [
  { id: "shape", label: "身形", icon: <Shapes size={15} /> },
  { id: "color", label: "顏色", icon: <Palette size={15} /> },
  { id: "expr", label: "表情", icon: <Smile size={15} /> },
  { id: "wear", label: "穿搭", icon: <Shirt size={15} /> },
  { id: "pattern", label: "花紋", icon: <Sparkles size={15} /> },
];

const clean = (f: FaceData): FaceData => normalizeFace(f) ?? f;

/** The colour card of whatever the current tab is about, or nothing. */
function Card({
  tab,
  face,
  slot,
  second,
  setSecond,
  change,
  patch,
}: {
  tab: Tab;
  face: FaceData;
  slot: Slot;
  second: boolean;
  setSecond: (v: boolean) => void;
  change: (p: Partial<FaceData>) => void;
  patch: (slot: Slot, w: Worn | null) => void;
}) {
  if (tab === "color") {
    return (
      <ColorCard
        title="身體"
        color={face.color}
        alpha={face.alpha ?? 100}
        pick={(color) => change({ color })}
        setAlpha={(a) => change({ alpha: a >= 100 ? undefined : a })}
      />
    );
  }
  if (tab === "expr" && face.blush) {
    return (
      <ColorCard
        title="腮紅"
        color={face.blush}
        pick={(blush) => change({ blush })}
      />
    );
  }
  const kind = face.pattern?.kind ?? "none";
  if (tab === "pattern" && PATTERN_COLOR[kind]) {
    return (
      <ColorCard
        title={`${PATTERN_LABEL[kind]}花紋`}
        color={face.pattern?.color ?? PATTERN_COLOR[kind]}
        pick={(color) => change({ pattern: { kind, color } })}
      />
    );
  }
  const w = wornOf(face)[slot];
  const def = w ? itemDef(w.item) : undefined;
  if (tab !== "wear" || !w || !def) return null;
  const hasSecond = def.art?.some((r) => r.includes("=")) ?? false;
  const useSecond = second && hasSecond;
  const key = useSecond ? "c2" : "c1";
  const fallback = useSecond ? (def.c2 ?? def.c1) : def.c1;
  return (
    <ColorCard
      title={def.label}
      color={w[key] ?? fallback}
      alpha={w.a ?? 100}
      pick={(c) => patch(slot, { ...w, [key]: c })}
      setAlpha={(a) => patch(slot, { ...w, a: a >= 100 ? undefined : a })}
      tabs={
        hasSecond && (
          <div className="fe-pal" role="tablist" aria-label="哪一個顏色">
            {[false, true].map((s) => (
              <button
                key={String(s)}
                type="button"
                role="tab"
                aria-selected={s === useSecond}
                className={s === useSecond ? "on" : ""}
                onClick={() => setSecond(s)}
              >
                {s ? "第二色" : "主色"}
              </button>
            ))}
          </div>
        )
      }
    />
  );
}

export function FaceEditor({
  face: initial,
  name = "Bot",
  close,
  save,
}: {
  face: FaceData;
  name?: string;
  close: () => void;
  save: (f: FaceData) => void;
}) {
  const [hist, setHist] = useState<FaceData[]>(() => [layered(clean(initial))]);
  const face = hist[hist.length - 1] ?? initial;
  const [tab, setTab] = useState<Tab>("wear");
  const [slot, setSlot] = useState<Slot>("head");
  const [state, setState] = useState<ExprState>("idle");
  const [second, setSecond] = useState(false);
  const [locked, setLocked] = useState<ReadonlySet<Category>>(new Set());
  const [sharing, setSharing] = useState(false);
  const shareBtn = useRef<HTMLButtonElement>(null);
  const commit = (f: FaceData) =>
    setHist((h) => [...h.slice(-49), layered(clean(f))]);
  const change = (p: Partial<FaceData>) => commit({ ...face, ...p });
  const patch = (s: Slot, w: Worn | null) => {
    const worn = { ...wornOf(face) };
    if (w) worn[s] = w;
    else delete worn[s];
    change({ worn });
  };
  const toggleLock = (c: Category) =>
    setLocked((l) => {
      const n = new Set(l);
      if (!n.delete(c)) n.add(c);
      return n;
    });
  const panel: PanelProps = { face, change, locked, toggleLock };
  return (
    <div
      className="fe-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="捏臉"
    >
      <aside className="fe-left">
        <div className="fe-top">
          <button
            type="button"
            className="fe-icon plain"
            aria-label="關閉"
            onClick={close}
          >
            <X size={18} />
          </button>
          <b>捏臉</b>
          <span className="grow" />
          <button
            type="button"
            className="fe-icon"
            aria-label="復原"
            disabled={hist.length < 2}
            onClick={() => setHist((h) => h.slice(0, -1))}
          >
            <Undo2 size={16} />
          </button>
          <button
            type="button"
            className="fe-icon"
            aria-label="再捏一次"
            title="再捏一次（鎖住的部分不會換）"
            onClick={() => commit(randomFace(face, Math.random, locked))}
          >
            <Dices size={16} />
          </button>
          <button
            ref={shareBtn}
            type="button"
            className="fe-icon"
            aria-label="分享與我的風格"
            aria-expanded={sharing}
            onClick={() => setSharing((v) => !v)}
          >
            <Share2 size={16} />
          </button>
          {sharing && (
            <SharePopover
              anchor={shareBtn}
              face={face}
              apply={commit}
              close={() => setSharing(false)}
            />
          )}
        </div>
        <FaceStage face={face} name={name} state={state} setState={setState} />
      </aside>
      <section className="fe-right">
        <div className="fe-tabs" role="tablist" aria-label="分類">
          {TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={tab === t.id}
              className={tab === t.id ? "on" : ""}
              onClick={() => setTab(t.id)}
            >
              {t.icon}
              {t.label}
            </button>
          ))}
        </div>
        {tab === "wear" && (
          <WornRow face={face} slot={slot} setSlot={setSlot} patch={patch} />
        )}
        <div className="fe-scroll">
          {tab === "shape" && <ShapePanel {...panel} />}
          {tab === "color" && <ColorPanel {...panel} />}
          {tab === "expr" && <ExprPanel {...panel} state={state} />}
          {tab === "pattern" && <PatternPanel {...panel} />}
          {tab === "wear" && (
            <ItemGrid
              face={face}
              slot={slot}
              patch={patch}
              locked={locked}
              toggleLock={toggleLock}
            />
          )}
        </div>
        <div className="fe-bottom">
          <Card
            tab={tab}
            face={face}
            slot={slot}
            second={second}
            setSecond={setSecond}
            change={change}
            patch={patch}
          />
          <div className="fe-foot">
            <Button
              variant="ghost"
              onClick={() => {
                addPreset(face);
                toast.saved();
              }}
            >
              <Bookmark size={15} />
              存成我的風格
            </Button>
            <span className="grow" />
            <Button onClick={close}>取消</Button>
            <Button variant="primary" onClick={() => save(clean(face))}>
              完成
            </Button>
          </div>
        </div>
      </section>
    </div>
  );
}
