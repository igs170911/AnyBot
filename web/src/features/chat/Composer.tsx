import { ArrowUp, Square } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import type { Bot } from "../../lib/api";
import { GroupPlus, MentionList } from "./GroupExtras";
import { isTouchDevice, keyAction } from "./keys";
import {
  applyMention,
  type MentionQuery,
  matchMembers,
  mentionQuery,
} from "./mention";

/** The input box. Enter sends, Shift+Enter breaks the line, Ctrl/Cmd+Enter interjects. */
export function Composer(props: {
  botName: string;
  /** In a group chat: the chat and its members (for the ＋ line and @ names). */
  group?: { chat: Bot; members: Bot[] };
  running: boolean;
  disabled: boolean;
  /** The unsent text, kept by the caller so it can be saved as a draft. */
  text: string;
  setText: (v: string | ((prev: string) => string)) => void;
  /** Called after a send, to empty the saved draft. */
  clearDraft: () => void;
  /** The user's last message: the up arrow in an empty box brings it back. */
  lastText: string;
  onSend: (text: string, mode: "queue" | "now") => void;
  onStop: () => void;
}) {
  const { text, setText } = props;
  const box = useRef<HTMLTextAreaElement>(null);
  const has = text.trim() !== "";
  const [at, setAt] = useState<MentionQuery | null>(null);
  const [active, setActive] = useState(0);
  const matches =
    at && props.group ? matchMembers(props.group.members, at.query) : [];
  const picking = matches.length > 0;

  const look = (el: HTMLTextAreaElement) => {
    setAt(props.group ? mentionQuery(el.value, el.selectionStart) : null);
    setActive(0);
  };
  const pick = (b: Bot) => {
    const el = box.current;
    if (!at || !el) return;
    const r = applyMention(text, el.selectionStart, at, b.name);
    setText(r.text);
    setAt(null);
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(r.caret, r.caret);
    });
  };

  const submit = (mode: "queue" | "now") => {
    if (!has || props.disabled) return;
    props.onSend(text.trim(), mode);
    props.clearDraft();
  };

  // The box follows its text; CSS stops it at 40% of the window height.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    void text;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [text]);

  return (
    <div className="composer">
      {props.group ? (
        <GroupPlus chat={props.group.chat} members={props.group.members} />
      ) : null}
      {picking ? (
        <MentionList matches={matches} active={active} pick={pick} />
      ) : null}
      <textarea
        ref={box}
        rows={1}
        value={text}
        placeholder={`傳訊息給 ${props.botName}`}
        aria-label="訊息"
        onChange={(e) => {
          setText(e.target.value);
          look(e.target);
        }}
        onKeyUp={(e) => {
          if (e.key.startsWith("Arrow") && !picking) look(e.currentTarget);
        }}
        onClick={(e) => look(e.currentTarget)}
        onKeyDown={(e) => {
          if (picking && !e.nativeEvent.isComposing) {
            const n = matches.length;
            const chosen = matches[active];
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setActive((active + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
              return;
            }
            if ((e.key === "Enter" || e.key === "Tab") && chosen) {
              e.preventDefault();
              pick(chosen);
              return;
            }
            if (e.key === "Escape") {
              e.preventDefault();
              setAt(null);
              return;
            }
          }
          if (
            e.key === "ArrowUp" &&
            text === "" &&
            props.lastText !== "" &&
            !e.nativeEvent.isComposing
          ) {
            e.preventDefault();
            setText(props.lastText);
            return;
          }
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
