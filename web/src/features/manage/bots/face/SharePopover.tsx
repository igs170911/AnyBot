import { Copy, Trash2 } from "lucide-react";
import { type RefObject, useEffect, useState } from "react";
import { BotFace } from "../../../../avatar/BotFace";
import { decodeFace, encodeFace, type FaceData } from "../../../../avatar/face";
import { copyText } from "../../../../lib/clipboard";
import { Button } from "../../../../ui/Button";
import { saving } from "../../../../ui/toastStore";
import { usePlacement } from "../../../../ui/usePlacement";
import { loadPresets, type Preset, removePreset } from "./presets";

/** 臉代碼 (copy, paste) and 我的風格 (saved looks to apply), under the share button. */
export function SharePopover({
  anchor,
  face,
  apply,
  close,
}: {
  anchor: RefObject<HTMLButtonElement | null>;
  face: FaceData;
  apply: (f: FaceData) => void;
  close: () => void;
}) {
  const pop = usePlacement<HTMLDivElement>(true, anchor, {
    side: "below",
    align: "end",
  });
  const [paste, setPaste] = useState("");
  const [note, setNote] = useState("");
  const [presets, setPresets] = useState<Preset[]>([]);
  useEffect(() => {
    let live = true;
    loadPresets().then(
      (l) => live && setPresets(l),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, []);
  const code = encodeFace(face);
  useEffect(() => {
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!pop.current?.contains(t) && !anchor.current?.contains(t)) close();
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && close();
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [anchor, close, pop]);
  const tryApply = () => {
    const f = decodeFace(paste);
    if (!f) return setNote("這不是臉代碼");
    apply(f);
    setPaste("");
    setNote("已套用");
  };
  return (
    <div className="fe-pop" ref={pop} role="dialog" aria-label="分享與我的風格">
      <b>臉代碼</b>
      <div className="fe-code">
        <input className="mono" readOnly value={code} aria-label="臉代碼" />
        <Button
          size="sm"
          onClick={async () =>
            setNote((await copyText(code)) ? "已複製" : "複製不了，請手動選取")
          }
        >
          <Copy size={14} />
          複製
        </Button>
      </div>
      <div className="fe-code">
        <input
          className="mono"
          placeholder="貼上別人的臉代碼"
          aria-label="貼上臉代碼"
          value={paste}
          onChange={(e) => {
            setPaste(e.target.value);
            setNote("");
          }}
        />
        <Button size="sm" disabled={!paste.trim()} onClick={tryApply}>
          套用
        </Button>
      </div>
      <small className="fe-note" aria-live="polite">
        {note}
      </small>
      <b>我的風格</b>
      {presets.length === 0 ? (
        <small className="fe-note">
          還沒有。按下面的「存成我的風格」存起來。
        </small>
      ) : (
        <ul className="fe-presets">
          {presets.map((p) => (
            <li key={p.id}>
              <button
                type="button"
                className="fe-preset"
                aria-label={`套用 ${p.name}`}
                onClick={() => {
                  apply(p.face);
                  setNote(`已套用「${p.name}」`);
                }}
              >
                <BotFace face={p.face} scale={1.2} />
                <span>{p.name}</span>
              </button>
              <button
                type="button"
                className="fe-eye"
                aria-label={`刪除 ${p.name}`}
                onClick={async () => {
                  const l = await saving(() => removePreset(p.id));
                  if (l) setPresets(l);
                }}
              >
                <Trash2 size={14} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
