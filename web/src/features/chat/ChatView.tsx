import { useRef } from "react";
import { BotFace } from "../../avatar/BotFace";
import type { Bot } from "../../lib/api";
import { Composer } from "./Composer";
import { moodOf } from "./chatState";
import { Messages } from "./Messages";
import { useChat } from "./useChat";
import "./chat.css";

const MOOD_LABEL = {
  idle: "待命",
  think: "思考中",
  type: "回答中",
  done: "完成",
  fail: "出錯了",
} as const;

/** How close to the bottom counts as "following" the newest text. */
const FOLLOW_PX = 160;

export function ChatView({ bot }: { bot: Bot }) {
  const chat = useChat(bot.id);
  const { state } = chat;
  const mood = moodOf(state);
  const following = useRef(true);

  return (
    <div className="chat">
      <div
        className="chat-scroll"
        onScroll={(e) => {
          const el = e.currentTarget;
          following.current =
            el.scrollHeight - el.scrollTop - el.clientHeight < FOLLOW_PX;
        }}
      >
        <div className="chat-col">
          {state.hasMore ? (
            <button type="button" className="older" onClick={chat.loadOlder}>
              更早的訊息
            </button>
          ) : null}
          {chat.ready && state.items.length === 0 ? (
            <p className="sub hello">跟 {bot.name} 說點什麼吧</p>
          ) : null}
          <Messages
            items={state.items}
            pending={state.pending}
            onRetry={(id) => chat.retry(id)}
          />
          <div
            ref={(el) => {
              if (el && following.current) el.scrollIntoView({ block: "end" });
            }}
          />
        </div>
      </div>
      <div className="chat-foot">
        <div className="chat-col">
          <div className="mood" aria-live="polite">
            <BotFace
              face={bot.face}
              scale={3}
              state={mood === "idle" ? undefined : mood}
            />
            <b>{MOOD_LABEL[mood]}</b>
          </div>
          {chat.error ? <p className="error">{chat.error}</p> : null}
          <Composer
            botName={bot.name}
            running={state.running}
            disabled={!chat.ready}
            onSend={(t, m) => chat.send(t, m)}
            onStop={() => chat.stop()}
          />
          {state.queue.map((q) => (
            <p key={q.seq} className="queued">
              <span className="q-text">
                已排入「{q.text}」，{bot.name} 會在這一輪結束後看到
              </span>
              <button type="button" onClick={() => chat.promote(q.seq)}>
                立刻插話
              </button>
              <button type="button" onClick={() => chat.cancel(q.seq)}>
                取消
              </button>
            </p>
          ))}
        </div>
      </div>
    </div>
  );
}
