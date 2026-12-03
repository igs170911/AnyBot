import { t, useT } from "../../i18n";
import { copyText } from "../../lib/clipboard";
import { RowButton } from "../../ui/RowButton";

/**
 * The words of one message in a panel above the box, where they can be
 * selected by dragging (or by the phone's own handles) and copied in part.
 * Nothing in here opens the message menu.
 */
export function SelectPanel(props: { text: string; done: () => void }) {
  useT();
  return (
    <section className="select-panel" aria-label={t("chat.select.label")}>
      <div className="seltext" data-selectable>
        {props.text}
      </div>
      <div className="select-bar">
        <RowButton
          onClick={() => {
            const picked = window.getSelection()?.toString() ?? "";
            if (picked) void copyText(picked);
          }}
        >
          {t("chat.select.copy")}
        </RowButton>
        <RowButton className="strong" onClick={props.done}>
          {t("chat.select.done")}
        </RowButton>
      </div>
    </section>
  );
}
