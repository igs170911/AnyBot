import { BotFace } from "../../../../avatar/BotFace";
import {
  type ExprState,
  type FaceData,
  wornCount,
} from "../../../../avatar/face";
import { PATTERN_LABEL } from "../../../../avatar/patterns";
import { t } from "../../../../i18n";
import { SHAPE_LABEL, STATE_NAME } from "./Panels";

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
    SHAPE_LABEL[face.shape] ?? face.shape,
    `${wornCount(face)} 個配件`,
    kind && kind !== "none" ? `${PATTERN_LABEL[kind]}花紋` : null,
    face.alpha ? `透明 ${face.alpha}%` : null,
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
      <div className="fe-states" role="toolbar" aria-label="預覽狀態">
        {STATE_LIST.map((s) => (
          <button
            key={s}
            type="button"
            className={s === state ? "on" : ""}
            aria-pressed={s === state}
            onClick={() => setState(s)}
          >
            {STATE_NAME[s]}
          </button>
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
