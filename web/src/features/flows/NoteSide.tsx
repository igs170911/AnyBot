import { Trash2, X } from "lucide-react";
import { useT } from "../../i18n";
import type { FlowNote } from "../../lib/api/flows";
import { FieldRow } from "../../ui/FieldRow";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { TextArea } from "../../ui/TextArea";
import { INK, noteColor, STICKY } from "./noteDraw";

/** The right panel for a selected note: its colour, its words, 刪除 (FR-wf-14). */
export function NoteSide({
  note,
  patch,
  remove,
  close,
}: {
  note: FlowNote;
  patch: (p: Partial<FlowNote>) => void;
  remove: () => void;
  close: () => void;
}) {
  const t = useT();
  const colors: readonly string[] = note.kind === "sticky" ? STICKY : INK;
  const kindName = {
    sticky: "sticky",
    pen: "pen",
    shape: "shape",
    text: "words",
  } as const;
  return (
    <aside
      className="fl-side fl-float"
      aria-label={t(`flows.note.${kindName[note.kind]}`)}
    >
      <div className="fl-side-head">
        <h2>{t(`flows.note.${kindName[note.kind]}`)}</h2>
        <IconButton icon={Trash2} label={t("flows.remove")} onClick={remove} />
        <IconButton icon={X} label={t("flows.closeSettings")} onClick={close} />
      </div>
      <div className="fl-side-body">
        <FieldRow label={t("flows.note.color")} stacked>
          <div
            className="fl-swatches"
            role="radiogroup"
            aria-label={t("flows.note.color")}
          >
            {colors.map((c) => (
              <RowButton
                key={c}
                role="radio"
                aria-checked={note.color === c}
                aria-label={t(
                  `flows.note.colors.${c}` as "flows.note.colors.ink",
                )}
                title={t(`flows.note.colors.${c}` as "flows.note.colors.ink")}
                className="fl-swatch"
                style={{ background: noteColor({ kind: note.kind, color: c }) }}
                onClick={() => patch({ color: c })}
              />
            ))}
          </div>
        </FieldRow>
        {note.kind === "sticky" || note.kind === "text" ? (
          <FieldRow label={t("flows.note.text")} stacked>
            <TextArea
              aria-label={t("flows.note.text")}
              rows={4}
              value={note.text}
              onChange={(e) => patch({ text: e.target.value })}
            />
          </FieldRow>
        ) : null}
      </div>
    </aside>
  );
}
