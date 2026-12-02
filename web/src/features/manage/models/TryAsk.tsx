import { Send } from "lucide-react";
import { useState } from "react";
import {
  ApiError,
  type ModelEvent,
  type Provider,
  tryAsk,
} from "../../../lib/api";
import { BrandLogo } from "../../../ui/BrandLogo";

/** 試問一句: the model is the one picked in the test card (or typed when there is no list). */
export function TryAsk({
  p,
  model,
  onModel,
}: {
  p: Provider;
  model: string;
  onModel: (m: string) => void;
}) {
  const [text, setText] = useState("");
  const [answer, setAnswer] = useState("");
  const [error, setError] = useState("");
  const [running, setRunning] = useState(false);
  const [secs, setSecs] = useState<number | null>(null);
  const [tokens, setTokens] = useState<number | null>(null);

  function onEvent(e: ModelEvent) {
    if (e.type === "text_delta") setAnswer((a) => a + e.text);
    if (e.type === "error") setError(e.message);
  }

  async function ask() {
    setAnswer("");
    setError("");
    setSecs(null);
    setTokens(null);
    setRunning(true);
    const t0 = Date.now();
    try {
      await tryAsk(p.id, model, text, (e) => {
        onEvent(e);
        if (e.type === "usage") setTokens(e.input + e.output);
      });
      setSecs(Math.round((Date.now() - t0) / 100) / 10);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "連不上伺服器");
    } finally {
      setRunning(false);
    }
  }

  // no list to pick from (not tested, or the service gives none): type a name
  const typed = p.models.length === 0;
  const can = !running && text.trim() && model.trim();

  return (
    <section className="sec" aria-label="試問一句">
      <div className="sec-h">
        <h3>試問一句</h3>
      </div>
      <div className="try">
        {typed && (
          <div className="try-model">
            <p className="meta">
              還沒有模型清單，可以按「重新測試」，或直接輸入模型名稱。
            </p>
            <input
              aria-label="模型"
              value={model}
              placeholder="模型名稱"
              onChange={(e) => onModel(e.target.value)}
            />
          </div>
        )}
        <div className="try-in">
          <BrandLogo size={22} provider={p} />
          <input
            aria-label="問題"
            value={text}
            placeholder="問一句話"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && can) void ask();
            }}
          />
          <button
            type="button"
            className="btn primary sm"
            disabled={!can}
            onClick={ask}
          >
            <Send size={14} />
            試問一句
          </button>
        </div>
        {(answer || running) && (
          <div className="ans">
            <BrandLogo size={26} provider={p} />
            <div>
              <div className="answer serif" aria-live="polite">
                {answer}
              </div>
              {secs !== null && (
                <div className="ans-meta">
                  {p.name}
                  <span>{model}</span>
                  <span>{secs} 秒</span>
                  {tokens !== null && <span>{tokens} token</span>}
                </div>
              )}
            </div>
          </div>
        )}
        {error && <p className="msg bad">{error}</p>}
      </div>
    </section>
  );
}
