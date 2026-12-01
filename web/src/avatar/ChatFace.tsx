import type { Bot } from "../lib/api";
import { BotFace } from "./BotFace";
import { H, W } from "./pix";

/** Scale of each member face in a stack, and how far the next one sits. */
const STACK_SCALE = 2;
const STACK_STEP = 6;
const STACK_MAX = 3;

/** The Bot's face; for a group chat, its first three members' faces stacked, offset to the lower right. */
export function ChatFace({
  bot,
  bots,
  scale,
}: {
  bot: Bot;
  bots: Bot[];
  /** Scale of a single Bot's face. */
  scale: number;
}) {
  if (bot.kind !== "group") return <BotFace face={bot.face} scale={scale} />;
  const faces = bot.members
    .slice(0, STACK_MAX)
    .map((id) => bots.find((b) => b.id === id))
    .filter((b): b is Bot => b !== undefined);
  if (faces.length === 0) return <BotFace face={bot.face} scale={scale} />;
  return (
    <span
      className="face-stack"
      role="img"
      aria-label={bot.name}
      style={{
        width: W * STACK_SCALE + (faces.length - 1) * STACK_STEP,
        height: H * STACK_SCALE + (faces.length - 1) * STACK_STEP,
      }}
    >
      {faces.map((m, i) => (
        <span
          key={m.id}
          className="face-stack-item"
          style={{ left: i * STACK_STEP, top: i * STACK_STEP, zIndex: i }}
        >
          <BotFace face={m.face} scale={STACK_SCALE} />
        </span>
      ))}
    </span>
  );
}
