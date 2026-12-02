import { BotFace } from "../../../../avatar/BotFace";
import { ALL_COLORS } from "../../../../avatar/colors";
import { EYE_LABEL, MOUTH_LABEL } from "../../../../avatar/expressions";
import {
  type ExprState,
  EYES,
  type FaceData,
  MOUTHS,
  PATTERNS,
  SHAPE_IDS,
} from "../../../../avatar/face";
import { type Category, FACE_COLORS } from "../../../../avatar/faces";
import { PK } from "../../../../avatar/palette";
import { PATTERN_LABEL } from "../../../../avatar/patterns";
import { Section, Tile } from "./Tile";

export const SHAPE_LABEL: Record<string, string> = {
  squircle: "方圓",
  blob: "圓團",
  gem: "寶石",
  cloud: "雲朵",
  hex: "六角",
  capsule: "膠囊",
  egg: "蛋蛋",
  ghost: "幽靈",
  cat: "貓貓",
  mushroom: "蘑菇",
  onigiri: "飯糰",
  slime: "史萊姆",
};

export type PanelProps = {
  face: FaceData;
  change: (patch: Partial<FaceData>) => void;
  locked: ReadonlySet<Category>;
  toggleLock: (c: Category) => void;
};

/** The face with only its body: what the tiles of one choice show. */
function bare(face: FaceData): FaceData {
  return {
    ...face,
    accessory: null,
    worn: {},
    eyes: face.eyes ?? "dot",
    mouth: face.mouth ?? "smile",
  };
}

const thumb = (face: FaceData) => <BotFace face={face} scale={3.2} crop />;

export function ShapePanel({ face, change, locked, toggleLock }: PanelProps) {
  return (
    <>
      <Section
        title="身形"
        locked={locked.has("shape")}
        toggleLock={() => toggleLock("shape")}
      />
      <div className="fe-grid">
        {SHAPE_IDS.map((s) => (
          <Tile
            key={s}
            on={face.shape === s}
            label={`形狀 ${s}`}
            name={SHAPE_LABEL[s] ?? s}
            pick={() => change({ shape: s })}
          >
            {thumb({ ...bare(face), shape: s })}
          </Tile>
        ))}
      </div>
    </>
  );
}

export function ColorPanel({ face, change, locked, toggleLock }: PanelProps) {
  const quick = [...FACE_COLORS, ...ALL_COLORS.slice(8, 20)];
  return (
    <>
      <Section
        title="身體顏色"
        locked={locked.has("color")}
        toggleLock={() => toggleLock("color")}
      />
      <div className="fe-grid">
        {quick.map((c) => (
          <Tile
            key={c}
            on={face.color === c}
            label={`身體顏色 ${c}`}
            name={c.toUpperCase()}
            pick={() => change({ color: c })}
          >
            {thumb({ ...bare(face), color: c })}
          </Tile>
        ))}
      </div>
    </>
  );
}

export function PatternPanel({ face, change, locked, toggleLock }: PanelProps) {
  const kind = face.pattern?.kind ?? "none";
  return (
    <>
      <Section
        title="花紋"
        locked={locked.has("pattern")}
        toggleLock={() => toggleLock("pattern")}
      />
      <div className="fe-grid">
        {PATTERNS.map((p) => (
          <Tile
            key={p}
            on={kind === p}
            label={`花紋 ${PATTERN_LABEL[p]}`}
            name={PATTERN_LABEL[p] ?? p}
            pick={() =>
              change({ pattern: p === "none" ? undefined : { kind: p } })
            }
          >
            {thumb({
              ...bare(face),
              pattern: p === "none" ? undefined : { kind: p },
            })}
          </Tile>
        ))}
      </div>
    </>
  );
}

const STATE_NAME: Record<ExprState, string> = {
  idle: "閒著",
  think: "想事情",
  type: "寫回答",
  wait: "等你",
  done: "做完",
  fail: "失敗",
};

export function ExprPanel({
  face,
  change,
  locked,
  toggleLock,
  state,
}: PanelProps & { state: ExprState }) {
  const over = face.expr?.[state];
  const eyes = over?.eyes ?? (state === "idle" ? face.eyes : undefined);
  const mouth = over?.mouth ?? (state === "idle" ? face.mouth : undefined);
  const set = (part: "eyes" | "mouth", v: string) => {
    if (state === "idle") change({ [part]: v });
    else change({ expr: { ...face.expr, [state]: { ...over, [part]: v } } });
  };
  const clear = () => {
    const { [state]: _gone, ...rest } = face.expr ?? {};
    change({ expr: rest });
  };
  const b = bare(face);
  return (
    <>
      {over && (
        <button type="button" className="fe-link" onClick={clear}>
          清除「{STATE_NAME[state]}」的自訂表情，改回預設
        </button>
      )}
      <Section
        title={
          state === "idle"
            ? "眼睛"
            : `眼睛（${STATE_NAME[state]}的樣子，不設就用預設）`
        }
        locked={locked.has("expr")}
        toggleLock={() => toggleLock("expr")}
      />
      <div className="fe-grid">
        {EYES.map((e) => (
          <Tile
            key={e}
            on={eyes === e}
            label={`眼睛 ${EYE_LABEL[e]}`}
            name={EYE_LABEL[e] ?? e}
            pick={() => set("eyes", e)}
          >
            {thumb({ ...b, eyes: e })}
          </Tile>
        ))}
      </div>
      <Section title="嘴巴" />
      <div className="fe-grid">
        {MOUTHS.map((m) => (
          <Tile
            key={m}
            on={mouth === m}
            label={`嘴巴 ${MOUTH_LABEL[m]}`}
            name={MOUTH_LABEL[m] ?? m}
            pick={() => set("mouth", m)}
          >
            {thumb({ ...b, mouth: m })}
          </Tile>
        ))}
      </div>
      <Section title="腮紅" />
      <div className="fe-grid">
        <Tile
          on={!face.blush}
          label="腮紅 關"
          name="沒有"
          pick={() => change({ blush: null })}
        >
          {thumb({ ...b, blush: null })}
        </Tile>
        <Tile
          on={!!face.blush}
          label="腮紅 開"
          name="有腮紅"
          pick={() => change({ blush: face.blush ?? PK })}
        >
          {thumb({ ...b, blush: face.blush ?? PK })}
        </Tile>
      </div>
    </>
  );
}

export { STATE_NAME };
