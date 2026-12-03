import { BotFace } from "../../../../avatar/BotFace";
import { ALL_COLORS } from "../../../../avatar/colors";
import {
  type ExprState,
  EYES,
  type FaceData,
  MOUTHS,
  PATTERNS,
  SHAPE_IDS,
} from "../../../../avatar/face";
import { type Category, FACE_COLORS } from "../../../../avatar/faces";
import {
  eyeLabel,
  mouthLabel,
  patternLabel,
  shapeLabel,
  stateName,
} from "../../../../avatar/names";
import { PK } from "../../../../avatar/palette";
import { t, useT } from "../../../../i18n";
import { Button } from "../../../../ui/Button";
import { Section, Tile } from "./Tile";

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
  useT();
  return (
    <>
      <Section
        title={t("face.panel.shape")}
        locked={locked.has("shape")}
        toggleLock={() => toggleLock("shape")}
      />
      <div className="fe-grid">
        {SHAPE_IDS.map((s) => (
          <Tile
            key={s}
            on={face.shape === s}
            label={t("face.panel.shapeTile", { s })}
            name={shapeLabel(s)}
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
  useT();
  const quick = [...FACE_COLORS, ...ALL_COLORS.slice(8, 20)];
  return (
    <>
      <Section
        title={t("face.panel.bodyColor")}
        locked={locked.has("color")}
        toggleLock={() => toggleLock("color")}
      />
      <div className="fe-grid">
        {quick.map((c) => (
          <Tile
            key={c}
            on={face.color === c}
            label={t("face.panel.bodyColorTile", { c })}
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
  useT();
  const kind = face.pattern?.kind ?? "none";
  return (
    <>
      <Section
        title={t("face.panel.pattern")}
        locked={locked.has("pattern")}
        toggleLock={() => toggleLock("pattern")}
      />
      <div className="fe-grid">
        {PATTERNS.map((p) => (
          <Tile
            key={p}
            on={kind === p}
            label={t("face.panel.patternTile", { name: patternLabel(p) })}
            name={patternLabel(p)}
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

export function ExprPanel({
  face,
  change,
  locked,
  toggleLock,
  state,
}: PanelProps & { state: ExprState }) {
  useT();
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
        <Button variant="ghost" size="sm" className="fe-link" onClick={clear}>
          {t("face.panel.clear", { state: stateName(state) })}
        </Button>
      )}
      <Section
        title={
          state === "idle"
            ? t("face.panel.eyes")
            : t("face.panel.eyesState", { state: stateName(state) })
        }
        locked={locked.has("expr")}
        toggleLock={() => toggleLock("expr")}
      />
      <div className="fe-grid">
        {EYES.map((e) => (
          <Tile
            key={e}
            on={eyes === e}
            label={t("face.panel.eyesTile", { name: eyeLabel(e) })}
            name={eyeLabel(e)}
            pick={() => set("eyes", e)}
          >
            {thumb({ ...b, eyes: e })}
          </Tile>
        ))}
      </div>
      <Section title={t("face.panel.mouth")} />
      <div className="fe-grid">
        {MOUTHS.map((m) => (
          <Tile
            key={m}
            on={mouth === m}
            label={t("face.panel.mouthTile", { name: mouthLabel(m) })}
            name={mouthLabel(m)}
            pick={() => set("mouth", m)}
          >
            {thumb({ ...b, mouth: m })}
          </Tile>
        ))}
      </div>
      <Section title={t("face.panel.blush")} />
      <div className="fe-grid">
        <Tile
          on={!face.blush}
          label={t("face.panel.blushOff")}
          name={t("face.panel.blushOffName")}
          pick={() => change({ blush: null })}
        >
          {thumb({ ...b, blush: null })}
        </Tile>
        <Tile
          on={!!face.blush}
          label={t("face.panel.blushOn")}
          name={t("face.panel.blushOnName")}
          pick={() => change({ blush: face.blush ?? PK })}
        >
          {thumb({ ...b, blush: face.blush ?? PK })}
        </Tile>
      </div>
    </>
  );
}
