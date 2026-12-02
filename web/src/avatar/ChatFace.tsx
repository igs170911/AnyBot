import type { Bot } from "../lib/api";
import { BotFace } from "./BotFace";
import { H, W } from "./pix";
import type { State } from "./states";

/** Front face as a share of the single-Bot scale, and the back faces as a share of the front. */
const FRONT = 0.67;
const BACK = 0.7;
/** How far each back face sits from the previous, as a share of the front face's width. */
const STEP = 0.3;

/**
 * The Bot's face; for a group chat, a stack: the front member full size at
 * the lower right, up to two others smaller behind it, peeking out to the
 * upper left. The front is the member answering, else the first one.
 */
export function ChatFace({
  bot,
  bots,
  scale,
  speaker,
  mood,
}: {
  bot: Bot;
  bots: Bot[];
  /** Scale of a single Bot's face. */
  scale: number;
  /** The member answering now, if any. */
  speaker?: number;
  /** How the front face looks. */
  mood?: State;
}) {
  if (bot.kind !== "group") {
    return <BotFace face={bot.face} scale={scale} state={mood} />;
  }
  const all = bot.members
    .map((id) => bots.find((b) => b.id === id))
    .filter((b): b is Bot => b !== undefined);
  const front = all.find((m) => m.id === speaker) ?? all[0];
  if (!front) return <BotFace face={bot.face} scale={scale} />;
  const backs = all.filter((m) => m !== front).slice(0, 2);
  const fs = scale * FRONT;
  const fw = W * fs;
  const fh = H * fs;
  const step = fw * STEP;
  const nb = backs.length;
  return (
    <span
      className="face-stack"
      data-front={front.id}
      role="img"
      aria-label={bot.name}
      style={{ width: fw + nb * step, height: fh + nb * step * 0.5 }}
    >
      {backs.map((m, i) => (
        <span
          key={m.id}
          className="face-stack-item"
          style={{ left: i * step, top: i * step * 0.5, zIndex: i }}
        >
          <BotFace face={m.face} scale={fs * BACK} />
        </span>
      ))}
      <span
        className="face-stack-item"
        style={{ left: nb * step, top: nb * step * 0.5, zIndex: 3 }}
      >
        <BotFace face={front.face} scale={fs} state={mood} />
      </span>
    </span>
  );
}
