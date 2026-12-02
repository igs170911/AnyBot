import { SmilePlus } from "lucide-react";
import { type RefObject, useRef } from "react";
import { t, useT } from "../../i18n";
import { type Align, usePlacement } from "../../ui/usePlacement";

/** The reactions offered at once; the rest sit under 「更多表情符號」. */
export const QUICK = ["❤️", "👍", "😂", "🎉", "🙏", "👀"];
export const MORE = [
  "😊",
  "😍",
  "🥹",
  "😮",
  "😢",
  "😡",
  "🤔",
  "👏",
  "🙌",
  "💪",
  "🔥",
  "✨",
  "✅",
  "❌",
  "💯",
  "🚀",
  "☕",
  "🍰",
  "🌟",
  "💡",
  "📌",
  "👌",
  "🤝",
  "🫶",
];

/** The picker: six quick ones, then a grid of 24 more. */
export function ReactionPicker(props: {
  mine: string[];
  onPick: (emoji: string) => void;
  /** What opened it, and which edge of that it lines up with. */
  anchor: RefObject<HTMLElement | null>;
  align: Align;
}) {
  useT();
  const pop = usePlacement(true, props.anchor, { align: props.align });
  return (
    <div
      className="react-pop"
      role="dialog"
      aria-label={t("chat.react.add")}
      ref={pop}
    >
      <div className="react-quick">
        {QUICK.map((e) => (
          <button
            key={e}
            type="button"
            className={props.mine.includes(e) ? "on" : undefined}
            aria-label={e}
            onClick={() => props.onPick(e)}
          >
            {e}
          </button>
        ))}
      </div>
      <div className="react-sep" />
      <p className="react-cap">{t("chat.react.more")}</p>
      <div className="react-grid">
        {MORE.map((e) => (
          <button
            key={e}
            type="button"
            className={props.mine.includes(e) ? "on" : undefined}
            aria-label={e}
            onClick={() => props.onPick(e)}
          >
            {e}
          </button>
        ))}
      </div>
    </div>
  );
}

/**
 * The reactions under an answer, like Slack: soft pills with emoji and count,
 * and on hover a ＋ pill that opens the picker right there. A new one pops in;
 * pressing yours takes it off.
 */
export function ReactionPills(props: {
  emojis: string[];
  onRemove: (emoji: string) => void;
  picking: boolean;
  setPicking: (open: boolean) => void;
  onPick: (emoji: string) => void;
}) {
  useT();
  const seen = useRef(new Set(props.emojis));
  const add = useRef<HTMLButtonElement>(null);
  if (props.emojis.length === 0) return null;
  const fresh = props.emojis.filter((e) => !seen.current.has(e));
  for (const e of props.emojis) seen.current.add(e);
  return (
    <div className="reacts">
      {props.emojis.map((e) => (
        <button
          key={e}
          type="button"
          className={fresh.includes(e) ? "react mine fresh" : "react mine"}
          title={t("chat.react.mine")}
          aria-label={t("chat.react.remove", { e })}
          onClick={() => props.onRemove(e)}
        >
          <span className="react-e">{e}</span>
          <span className="react-n">1</span>
        </button>
      ))}
      <button
        type="button"
        className="react add"
        ref={add}
        title={t("chat.react.add")}
        aria-label={t("chat.react.addAnother")}
        aria-expanded={props.picking}
        onClick={() => props.setPicking(!props.picking)}
      >
        <SmilePlus size={15} />
      </button>
      {props.picking ? (
        <ReactionPicker
          anchor={add}
          align="start"
          mine={props.emojis}
          onPick={(e) => {
            props.setPicking(false);
            props.onPick(e);
          }}
        />
      ) : null}
    </div>
  );
}
