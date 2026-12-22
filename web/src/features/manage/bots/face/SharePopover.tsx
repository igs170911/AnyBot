import { Copy, Trash2 } from "lucide-react";
import { type RefObject, useEffect, useState } from "react";
import { BotFace } from "../../../../avatar/BotFace";
import { decodeFace, encodeFace, type FaceData } from "../../../../avatar/face";
import { t, useT } from "../../../../i18n";
import { copyText } from "../../../../lib/clipboard";
import { isEscape } from "../../../../lib/ime";
import { Button } from "../../../../ui/Button";
import { IconButton } from "../../../../ui/IconButton";
import { RowButton } from "../../../../ui/RowButton";
import { TextField } from "../../../../ui/TextField";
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
  useT();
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
    const esc = (e: KeyboardEvent) => isEscape(e) && close();
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [anchor, close, pop]);
  const tryApply = () => {
    const f = decodeFace(paste);
    if (!f) return setNote(t("face.sharing.notCode"));
    apply(f);
    setPaste("");
    setNote(t("face.sharing.applied"));
  };
  return (
    <div
      className="fe-pop"
      ref={pop}
      role="dialog"
      aria-label={t("face.share")}
    >
      <b>{t("face.sharing.code")}</b>
      <div className="fe-code">
        <TextField
          className="mono"
          readOnly
          value={code}
          aria-label={t("face.sharing.code")}
        />
        <Button
          size="sm"
          onClick={async () =>
            setNote(
              (await copyText(code))
                ? t("face.sharing.copied")
                : t("face.sharing.copyFail"),
            )
          }
        >
          <Copy size={14} />
          {t("face.sharing.copy")}
        </Button>
      </div>
      <div className="fe-code">
        <TextField
          className="mono"
          placeholder={t("face.sharing.paste")}
          aria-label={t("face.sharing.pasteLabel")}
          value={paste}
          onChange={(e) => {
            setPaste(e.target.value);
            setNote("");
          }}
        />
        <Button size="sm" disabled={!paste.trim()} onClick={tryApply}>
          {t("face.sharing.apply")}
        </Button>
      </div>
      <small className="fe-note" aria-live="polite">
        {note}
      </small>
      <b>{t("face.sharing.mine")}</b>
      {presets.length === 0 ? (
        <small className="fe-note">{t("face.sharing.none")}</small>
      ) : (
        <ul className="fe-presets">
          {presets.map((p) => (
            <li key={p.id}>
              <RowButton
                className="fe-preset"
                aria-label={t("face.sharing.applyName", { name: p.name })}
                onClick={() => {
                  apply(p.face);
                  setNote(t("face.sharing.appliedName", { name: p.name }));
                }}
              >
                <BotFace face={p.face} scale={1.2} />
                <span>{p.name}</span>
              </RowButton>
              <IconButton
                icon={Trash2}
                className="fe-eye"
                label={t("face.sharing.deleteName", { name: p.name })}
                onClick={async () => {
                  const l = await saving(() => removePreset(p.id));
                  if (l) setPresets(l);
                }}
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
