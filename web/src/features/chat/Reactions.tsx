import { useRef } from "react";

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
}) {
  return (
    <div className="react-pop" role="dialog" aria-label="新增表情回應">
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
      <p className="react-cap">更多表情符號</p>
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

/** The reactions under an answer; a new one pops in. Pressing one takes it off. */
export function ReactionPills(props: {
  emojis: string[];
  onRemove: (emoji: string) => void;
}) {
  const seen = useRef(new Set(props.emojis));
  if (props.emojis.length === 0) return null;
  const fresh = props.emojis.filter((e) => !seen.current.has(e));
  for (const e of props.emojis) seen.current.add(e);
  return (
    <div className="reacts">
      {props.emojis.map((e) => (
        <button
          key={e}
          type="button"
          className={fresh.includes(e) ? "react mine pop" : "react mine"}
          title="移除這個回應"
          aria-label={`移除回應 ${e}`}
          onClick={() => props.onRemove(e)}
        >
          {e}
        </button>
      ))}
    </div>
  );
}
