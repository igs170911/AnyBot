import { Mic } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import type { AttachmentInfo, Bot, SlashSkill } from "../../lib/api";
import { composing, isEnter, isEscape } from "../../lib/ime";
import { IconButton } from "../../ui/IconButton";
import { TextArea } from "../../ui/TextArea";
import { Chips, DropCover, PaperclipButton, useDropFiles } from "./Attachments";
import { pastedName, useAttachments } from "./attachmentState";
import { GroupPlus, MentionList } from "./GroupExtras";
import { isTouchDevice, keyAction, sendMode } from "./keys";
import {
  applyMention,
  type MentionQuery,
  matchMembers,
  mentionQuery,
} from "./mention";
import { ReplyBar } from "./ReplyQuote";
import { SendButtons } from "./SendButtons";
import { SlashList } from "./SlashList";
import {
  applySlash,
  btwQuestion,
  isCommand,
  matchSkills,
  type SlashQuery,
  slashQuery,
  withCommands,
  withQuote,
} from "./slash";
import { useBotSkills } from "./useBotSkills";

/** The input box. Enter sends, Shift+Enter breaks the line, Ctrl/Cmd+Enter sends the other way. */
export function Composer(props: {
  botName: string;
  /** The Bot (or group chat) the files are for: its attachment rules apply. */
  botId: number;
  /** The conversation, for the commands of its external agent; none yet before it is loaded. */
  threadId?: number | null;
  /** In a group chat: the chat and its members (for the ＋ line and @ names). */
  group?: { chat: Bot; members: Bot[] };
  /** In a one-to-one chat: the Bots an `@` can name, which the Bot is then asked (#449 9.2). */
  askable?: { id: number; name: string }[];
  /** A message to reply to: shown above the box and sent in front of what is typed. */
  quote?: { text: string; who: string };
  running: boolean;
  /** The unsent text, kept by the caller so it can be saved as a draft. */
  text: string;
  setText: (v: string | ((prev: string) => string)) => void;
  /** Called after a send, to empty the saved draft. */
  clearDraft: () => void;
  /** The user's last message: the up arrow in an empty box brings it back. */
  lastText: string;
  onSend: (
    text: string,
    mode: "queue" | "now",
    files: AttachmentInfo[],
  ) => void;
  /**
   * The Bot is waiting for an answer: what is typed here is that answer (there
   * is no second box in the card). `false` when it did not get there.
   */
  onAnswer?: (text: string) => Promise<boolean>;
  onStop: () => void;
  /** `/btw …` asks beside the chat (the server says why a group cannot). `false` when it cannot be asked yet. */
  onAside?: (question: string) => boolean;
  /** Live voice chat toggle button beside send (1:1 chats). */
  voiceActive?: boolean;
  onToggleVoice?: () => void;
}) {
  useT();
  const { text, setText } = props;
  const textRef = useRef(text);
  textRef.current = text;
  const box = useRef<HTMLTextAreaElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const att = useAttachments(props.botId);
  const has = text.trim() !== "" || att.files.length > 0;
  const over = useDropFiles(att.add);
  const [at, setAt] = useState<MentionQuery | null>(null);
  const [active, setActive] = useState(0);
  const names = props.group?.members ?? props.askable ?? [];
  const matches = at ? matchMembers(names, at.query) : [];
  const [slash, setSlash] = useState<SlashQuery | null>(null);
  const skills = useBotSkills(
    props.botId,
    props.threadId ?? null,
    slash !== null,
  );
  const slashMatches = slash
    ? matchSkills(withCommands(skills), slash.query)
    : [];
  const picking = matches.length > 0 || slashMatches.length > 0;

  const [replying, setReplying] = useState<{
    text: string;
    who: string;
  } | null>(null);
  const { quote } = props;
  useEffect(() => {
    if (!quote) return;
    setReplying(quote);
    requestAnimationFrame(() => box.current?.focus());
  }, [quote]);

  // set together with the picked text, not a frame later: the next key may come before that
  const caret = useRef<number | null>(null);
  useLayoutEffect(() => {
    const el = box.current;
    if (caret.current === null || !el) return;
    el.focus();
    el.setSelectionRange(caret.current, caret.current);
    caret.current = null;
  });

  const look = (el: HTMLTextAreaElement) => {
    setAt(names.length > 0 ? mentionQuery(el.value, el.selectionStart) : null);
    setSlash(props.group ? null : slashQuery(el.value, el.selectionStart));
    setActive(0);
  };
  const pickSkill = (s: SlashSkill) => {
    const el = box.current;
    if (!el) return;
    const r = applySlash(s);
    setText(r.text);
    setSlash(null);
    caret.current = r.caret;
  };
  const pick = (b: { name: string }) => {
    const el = box.current;
    if (!at || !el) return;
    const r = applyMention(text, el.selectionStart, at, b.name);
    setText(r.text);
    setAt(null);
    caret.current = r.caret;
  };

  // files and commands are messages of their own, also while a question is open
  const answers =
    props.onAnswer !== undefined &&
    att.files.length === 0 &&
    !isCommand(text, skills);

  const submit = (mode: "queue" | "now") => {
    if (!has || att.busy) return;
    const typed = text.trim();
    const whole = replying ? withQuote(typed, replying.text) : typed;
    const aside = props.onAside ? btwQuestion(whole) : null;
    if (aside !== null) {
      // files stay: a side question takes none along
      if (btwQuestion(typed) === "" || !props.onAside?.(aside)) return;
      props.clearDraft();
    } else if (answers) {
      const restore = () =>
        setText((now) => [whole, now].filter(Boolean).join("\n"));
      setText("");
      textRef.current = "";
      props.onAnswer?.(whole).then((ok) => {
        if (ok) {
          if (textRef.current === "") props.clearDraft();
        } else {
          // never lose the words: they go back before whatever was typed since
          restore();
        }
      }, restore);
    } else {
      props.onSend(whole, mode, att.files);
      att.clear();
      props.clearDraft();
    }
    setReplying(null);
    setAt(null);
    setSlash(null);
  };

  // The box follows its text; CSS stops it at 40% of the window height.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    void text;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [text]);

  const paste = (e: React.ClipboardEvent) => {
    const pics = Array.from(e.clipboardData.files).filter((f) =>
      f.type.startsWith("image/"),
    );
    if (pics.length === 0) return;
    // cells copied from a sheet come as text and a picture of it: the text is what was meant
    if (e.clipboardData.getData("text/plain") !== "") return;
    e.preventDefault();
    att.add(
      pics.map((f, i) => new File([f], pastedName(f, i), { type: f.type })),
    );
  };

  return (
    <>
      {over ? <DropCover /> : null}
      <Chips
        files={att.files}
        busy={att.busy}
        error={att.error}
        onRemove={att.remove}
      />
      {replying ? (
        <ReplyBar
          who={replying.who}
          text={replying.text}
          onCancel={() => setReplying(null)}
        />
      ) : null}
      <div className="composer" ref={bar}>
        {props.group ? (
          <GroupPlus chat={props.group.chat} members={props.group.members} />
        ) : null}
        {picking ? (
          <MentionList
            matches={matches}
            label={t(
              props.group ? "chat.composer.members" : "chat.composer.askable",
            )}
            active={active}
            pick={pick}
            anchor={bar}
          />
        ) : null}
        {slashMatches.length > 0 ? (
          <SlashList
            matches={slashMatches}
            active={active}
            pick={pickSkill}
            anchor={bar}
          />
        ) : null}
        <PaperclipButton onPick={att.add} />
        <TextArea
          ref={box}
          onPaste={paste}
          rows={1}
          value={text}
          placeholder={t(
            props.onAnswer
              ? "chat.composer.answerTo"
              : "chat.composer.placeholder",
            { name: props.botName },
          )}
          aria-label={t("chat.composer.label")}
          onChange={(e) => {
            setText(e.target.value);
            look(e.target);
          }}
          onKeyUp={(e) => {
            if (e.key.startsWith("Arrow") && !picking) look(e.currentTarget);
          }}
          onClick={(e) => look(e.currentTarget)}
          onKeyDown={(e) => {
            if (picking && !composing(e)) {
              const n = matches.length || slashMatches.length;
              const bot = matches[active];
              const skill = bot ? undefined : slashMatches[active];
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setActive((active + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
                return;
              }
              if ((isEnter(e) || e.key === "Tab") && (bot || skill)) {
                e.preventDefault();
                if (bot) pick(bot);
                else if (skill) pickSkill(skill);
                return;
              }
              if (isEscape(e)) {
                e.preventDefault();
                setAt(null);
                setSlash(null);
                return;
              }
            }
            if (isEscape(e) && replying) {
              e.preventDefault();
              setReplying(null);
              return;
            }
            if (
              e.key === "ArrowUp" &&
              text === "" &&
              props.lastText !== "" &&
              !composing(e)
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
                isComposing: composing(e),
              },
              isTouchDevice(),
            );
            if (act === "none") return;
            e.preventDefault();
            submit(sendMode(act, props.running));
          }}
        />
        {props.onToggleVoice ? (
          <IconButton
            icon={Mic}
            label={t(
              props.voiceActive ? "chat.voice.close" : "chat.voice.open",
            )}
            aria-pressed={Boolean(props.voiceActive)}
            onClick={props.onToggleVoice}
          />
        ) : null}
        <SendButtons
          running={props.running}
          answering={answers}
          has={has && !att.busy}
          onSend={submit}
          onStop={props.onStop}
        />
      </div>
    </>
  );
}
