import { Send } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import {
  ApiError,
  type ModelEvent,
  type Provider,
  tryAsk,
} from "../../../lib/api";
import { isEnter } from "../../../lib/ime";
import { BrandLogo } from "../../../ui/BrandLogo";
import { Button } from "../../../ui/Button";
import { Section } from "../../../ui/Section";
import { TextField } from "../../../ui/TextField";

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
  useT();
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
      setError(e instanceof ApiError ? e.message : t("models.try.unreachable"));
    } finally {
      setRunning(false);
    }
  }

  // no list to pick from (not tested, or the service gives none): type a name
  const typed = p.models.length === 0;
  const can = !running && text.trim() && model.trim();

  return (
    <Section title={t("models.try.title")} label={t("models.try.title")}>
      <div className="try">
        {typed && (
          <div className="try-model">
            <p className="meta">{t("models.try.noList")}</p>
            <TextField
              aria-label={t("models.try.model")}
              value={model}
              placeholder={t("models.try.modelName")}
              onChange={(e) => onModel(e.target.value)}
            />
          </div>
        )}
        <div className="try-in">
          <BrandLogo size={22} provider={p} />
          <TextField
            aria-label={t("models.try.question")}
            value={text}
            placeholder={t("models.try.ask")}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (isEnter(e) && can) void ask();
            }}
          />
          <Button variant="primary" size="sm" disabled={!can} onClick={ask}>
            <Send size={16} />
            {t("models.try.title")}
          </Button>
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
                  <span>{t("models.try.secs", { n: secs })}</span>
                  {tokens !== null && <span>{tokens} token</span>}
                </div>
              )}
            </div>
          </div>
        )}
        {error && <p className="msg bad">{error}</p>}
      </div>
    </Section>
  );
}
