import { Dices, Wand2 } from "lucide-react";
import { useState } from "react";
import { BotFace, type FaceData } from "../../../avatar/BotFace";
import { FACE_COLORS, randomFace } from "../../../avatar/faces";
import { ACCESSORIES, SHAPES } from "../../../avatar/pix";

const GREY = "#a8a29a";
const HEX = /^#[0-9a-fA-F]{6}$/;

function Choice({
  on,
  label,
  pick,
  children,
}: {
  on: boolean;
  label: string;
  pick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      className={`face-opt${on ? " on" : ""}`}
      aria-label={label}
      aria-pressed={on}
      onClick={pick}
    >
      {children}
    </button>
  );
}

export function FaceDialog({
  face: initial,
  close,
  save,
}: {
  face: FaceData;
  close: () => void;
  save: (f: FaceData) => void;
}) {
  const [face, setFace] = useState(initial);
  const [hex, setHex] = useState(initial.color);
  const change = (patch: Partial<FaceData>) => setFace({ ...face, ...patch });
  return (
    <div className="overlay">
      <div className="dialog face-dialog" role="dialog" aria-label="捏臉">
        <h2>
          <Wand2 size={18} />
          捏臉
        </h2>
        <div className="face-body">
          <div
            className="face-preview"
            data-testid="face-preview"
            data-face={JSON.stringify(face)}
          >
            <BotFace face={face} scale={8} />
          </div>
          <div className="face-opts">
            <h4 className="sub">形狀</h4>
            <div className="face-grid">
              {SHAPES.map((s) => (
                <Choice
                  key={s}
                  on={face.shape === s}
                  label={`形狀 ${s}`}
                  pick={() => change({ shape: s })}
                >
                  <BotFace
                    face={{ shape: s, accessory: null, color: GREY }}
                    scale={2}
                  />
                </Choice>
              ))}
            </div>
            <h4 className="sub">配件</h4>
            <div className="face-grid">
              {[null, ...ACCESSORIES].map((a) => (
                <Choice
                  key={a ?? "none"}
                  on={face.accessory === a}
                  label={`配件 ${a ?? "無"}`}
                  pick={() => change({ accessory: a })}
                >
                  <BotFace
                    face={{ shape: "squircle", accessory: a, color: GREY }}
                    scale={2}
                  />
                </Choice>
              ))}
            </div>
            <h4 className="sub">顏色</h4>
            <div className="colors">
              {FACE_COLORS.map((c) => (
                <button
                  key={c}
                  type="button"
                  className={`swatch${face.color === c ? " on" : ""}`}
                  style={{ background: c }}
                  aria-label={`顏色 ${c}`}
                  onClick={() => {
                    change({ color: c });
                    setHex(c);
                  }}
                />
              ))}
              <input
                className="mono hex"
                aria-label="自訂顏色"
                value={hex}
                maxLength={7}
                onChange={(e) => {
                  setHex(e.target.value);
                  if (HEX.test(e.target.value))
                    change({ color: e.target.value.toLowerCase() });
                }}
              />
            </div>
          </div>
        </div>
        <div className="actions spread">
          <button
            type="button"
            className="btn"
            onClick={() => {
              const next = randomFace(face);
              setFace(next);
              setHex(next.color);
            }}
          >
            <Dices size={15} />
            再捏一次
          </button>
          <span className="grow" />
          <button type="button" className="btn" onClick={close}>
            取消
          </button>
          <button
            type="button"
            className="btn primary"
            onClick={() => save(face)}
          >
            好
          </button>
        </div>
      </div>
    </div>
  );
}
