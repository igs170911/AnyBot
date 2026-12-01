import { ArrowUp, Square } from "lucide-react";
import { useRef, useState } from "react";
import { isTouchDevice, keyAction } from "./keys";

/** The input box. Enter sends, Shift+Enter breaks the line, Ctrl/Cmd+Enter interjects. */
export function Composer(props: {
  botName: string;
  running: boolean;
  disabled: boolean;
  onSend: (text: string, mode: "queue" | "now") => void;
  onStop: () => void;
}) {
  const [text, setText] = useState("");
  const box = useRef<HTMLTextAreaElement>(null);
  const has = text.trim() !== "";

  const submit = (mode: "queue" | "now") => {
    if (!has || props.disabled) return;
    props.onSend(text.trim(), mode);
    setText("");
    if (box.current) box.current.style.height = "";
  };

  const grow = (el: HTMLTextAreaElement) => {
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
  };

  return (
    <div className="composer">
      <textarea
        ref={box}
        rows={1}
        value={text}
        placeholder={`傳訊息給 ${props.botName}`}
        aria-label="訊息"
        onChange={(e) => {
          setText(e.target.value);
          grow(e.target);
        }}
        onKeyDown={(e) => {
          const act = keyAction(
            {
              key: e.key,
              shiftKey: e.shiftKey,
              metaKey: e.metaKey,
              ctrlKey: e.ctrlKey,
              isComposing: e.nativeEvent.isComposing,
            },
            isTouchDevice(),
          );
          if (act === "none") return;
          e.preventDefault();
          submit(act === "send" ? "queue" : "now");
        }}
      />
      {props.running && has ? (
        <button
          type="button"
          className="round"
          aria-label="送出"
          onClick={() => submit("queue")}
        >
          <ArrowUp size={18} />
        </button>
      ) : null}
      {props.running ? (
        <button
          type="button"
          className="round dark"
          aria-label="停止"
          onClick={props.onStop}
        >
          <Square size={14} fill="currentColor" />
        </button>
      ) : (
        <button
          type="button"
          className={`round${has ? " dark" : ""}`}
          aria-label="送出"
          disabled={!has || props.disabled}
          onClick={() => submit("queue")}
        >
          <ArrowUp size={18} />
        </button>
      )}
    </div>
  );
}
