import { BotFace } from "../../../../avatar/BotFace";
import {
  type ExprState,
  type FaceData,
  wornCount,
} from "../../../../avatar/face";
import { patternLabel, shapeLabel, stateName } from "../../../../avatar/names";
import { t, useT } from "../../../../i18n";
import { RowButton } from "../../../../ui/RowButton";

const STATE_LIST: ExprState[] = [
  "idle",
  "think",
  "type",
  "wait",
  "done",
  "fail",
];

export function summary(face: FaceData): string {
  const kind = face.pattern?.kind;
  return [
    shapeLabel(face.shape),
    t("face.stage.parts", { n: wornCount(face) }),
    kind && kind !== "none"
      ? t("face.patternOf", { pattern: patternLabel(kind) })
      : null,
    face.alpha ? t("face.stage.alpha", { n: face.alpha }) : null,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The left side: a big animated face on a soft glow, its name, state switcher and small previews. */
export function FaceStage({
  face,
  name,
  state,
  setState,
}: {
  face: FaceData;
  name: string;
  state: ExprState;
  setState: (s: ExprState) => void;
}) {
  useT();
  return (
    <div className="fe-stage">
      <div
        className="fe-glow"
        style={{ "--fe-glow": face.color } as React.CSSProperties}
        aria-hidden
      />
      <div
        className="fe-avatar"
        data-state={state}
        data-testid="face-preview"
        data-face={JSON.stringify(face)}
      >
        <BotFace face={face} scale={9} full state={state} title={name} />
        <i className="fe-ground" />
      </div>
      <div className="fe-name">{name}</div>
      <div className="fe-summary">{summary(face)}</div>
      <div
        className="fe-states"
        role="toolbar"
        aria-label={t("face.stage.previewState")}
      >
        {STATE_LIST.map((s) => (
          <RowButton
            key={s}
            className={s === state ? "on" : ""}
            aria-pressed={s === state}
            onClick={() => setState(s)}
          >
            {stateName(s)}
          </RowButton>
        ))}
      </div>
      <div className="fe-minis">
        <span className="fe-mini light">
          <BotFace face={face} scale={1.3} full state={state} />
        </span>
        <span className="fe-mini dark">
          <BotFace face={face} scale={1.3} full state={state} />
        </span>
        <span className="fe-mini rail">
          <BotFace face={face} scale={1.5} state={state} />
          <small>{t("facePresets.railPreview")}</small>
        </span>
      </div>
    </div>
  );
}
