import { Send } from "lucide-react";
import { useState } from "react";
import {
  ApiError,
  type ModelEvent,
  type Provider,
  tryAsk,
} from "../../../lib/api";

export function TryAsk({ p }: { p: Provider }) {
  const [model, setModel] = useState(p.models[0] ?? "");
  // the typed or chosen name, or the first of a list that arrived since
  const picked = p.models.includes(model) ? model : (p.models[0] ?? model);
  const [text, setText] = useState("");
  const [answer, setAnswer] = useState("");
  const [error, setError] = useState("");
  const [running, setRunning] = useState(false);

  function onEvent(e: ModelEvent) {
    if (e.type === "text_delta") setAnswer((a) => a + e.text);
    if (e.type === "error") setError(e.message);
  }

  async function ask() {
    setAnswer("");
    setError("");
    setRunning(true);
    try {
      await tryAsk(p.id, picked, text, onEvent);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "連不上伺服器");
    } finally {
      setRunning(false);
    }
  }

  // no list to pick from (not tested, or the service gives none): type a name
  const typed = p.models.length === 0;

  return (
    <div className="try">
      {typed && (
        <p className="meta">
          還沒有模型清單，可以按「重新測試」，或直接輸入模型名稱。
        </p>
      )}
      <div className="try-row">
        {typed ? (
          <input
            aria-label="模型"
            value={model}
            placeholder="模型名稱"
            onChange={(e) => setModel(e.target.value)}
          />
        ) : (
          <select
            aria-label="模型"
            value={picked}
            onChange={(e) => setModel(e.target.value)}
          >
            {p.models.map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
        )}
        <input
          aria-label="問題"
          value={text}
          placeholder="問一句話"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && text.trim() && picked.trim() && !running)
              void ask();
          }}
        />
        <button
          type="button"
          className="btn primary"
          disabled={running || !text.trim() || !picked.trim()}
          onClick={ask}
        >
          <Send size={15} />
          試問一句
        </button>
      </div>
      {(answer || running) && (
        <div className="answer" aria-live="polite">
          {answer}
        </div>
      )}
      {error && <p className="msg bad">{error}</p>}
    </div>
  );
}
