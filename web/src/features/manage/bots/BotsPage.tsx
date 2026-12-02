import { Plus, SlidersHorizontal, Undo2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ChatFace } from "../../../avatar/ChatFace";
import { ApiError, api, type Bot } from "../../../lib/api";
import { go } from "../../../lib/router";
import { BotPage } from "./BotPage";
import { NewBotDialog } from "./NewBotDialog";
import "./bots.css";
import { Button } from "../../../ui/Button";

function Grid({ openNew }: { openNew: boolean }) {
  const [bots, setBots] = useState<Bot[] | null>(null);
  const [gone, setGone] = useState<Bot[]>([]);
  const [adding, setAdding] = useState(openNew);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setBots(await api.bots());
      setGone(await api.bots(true));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "讀不到 Bot 清單");
    }
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);

  async function restore(id: number) {
    try {
      await api.restoreBot(id);
      await reload();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "復原不了");
    }
  }

  return (
    <>
      <div className="page-head">
        <Button onClick={() => setAdding(true)}>
          <Plus size={16} />新 Bot
        </Button>
      </div>
      {error && <p className="msg bad">{error}</p>}
      {bots && (
        <ul className="tiles big">
          {bots.map((b) => (
            <li key={b.id}>
              <a className="tile" href={`#/manage/bot/${b.id}`}>
                <ChatFace bot={b} bots={bots} scale={5} />
                <span>{b.name}</span>
              </a>
            </li>
          ))}
          <li>
            <a className="tile dashed" href="#/manage/bot/default">
              <SlidersHorizontal size={28} />
              <span>所有 Bot 的預設</span>
            </a>
          </li>
        </ul>
      )}
      {gone.length > 0 && (
        <ul className="gone">
          {gone.map((b) => (
            <li key={b.id}>
              <span className="sub">已刪除 {b.name}</span>
              <button
                type="button"
                className="link-btn"
                onClick={() => void restore(b.id)}
              >
                <Undo2 size={14} />
                復原
              </button>
            </li>
          ))}
        </ul>
      )}
      {adding && (
        <NewBotDialog
          close={() => {
            setAdding(false);
            if (openNew) go("#/manage/bot");
          }}
          created={(id) => go(`#/manage/bot/${id}`)}
        />
      )}
    </>
  );
}

export function BotsPage({ sub }: { sub?: string }) {
  if (sub && sub !== "new") return <BotPage key={sub} who={sub} />;
  return (
    <>
      <h1>Bot</h1>
      <Grid key={sub} openNew={sub === "new"} />
    </>
  );
}
