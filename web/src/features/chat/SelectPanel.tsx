import { copyText } from "../../lib/clipboard";

/**
 * The words of one message in a panel above the box, where they can be
 * selected by dragging (or by the phone's own handles) and copied in part.
 * Nothing in here opens the message menu.
 */
export function SelectPanel(props: { text: string; done: () => void }) {
  return (
    <section className="select-panel" aria-label="選取文字">
      <div className="seltext" data-selectable>
        {props.text}
      </div>
      <div className="select-bar">
        <button
          type="button"
          onClick={() => {
            const picked = window.getSelection()?.toString() ?? "";
            if (picked) void copyText(picked);
          }}
        >
          複製所選
        </button>
        <button type="button" className="strong" onClick={props.done}>
          完成
        </button>
      </div>
    </section>
  );
}
