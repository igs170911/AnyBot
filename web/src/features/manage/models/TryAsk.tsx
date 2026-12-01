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
      await tryAsk(p.id, model, text, onEvent);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "連不上伺服器");
    } finally {
      setRunning(false);
    }
  }

  if (p.models.length === 0)
    return <p className="meta">先按「重新測試」找到模型，才能試問。</p>;

  return (
    <div className="try">
      <div className="try-row">
        <select
          aria-label="模型"
          value={model}
          onChange={(e) => setModel(e.target.value)}
        >
          {p.models.map((m) => (
            <option key={m}>{m}</option>
          ))}
        </select>
        <input
          aria-label="問題"
          value={text}
          placeholder="問一句話"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && text.trim() && !running) void ask();
          }}
        />
        <button
          type="button"
          className="btn primary"
          disabled={running || !text.trim()}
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
