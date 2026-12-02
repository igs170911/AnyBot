import { ArrowRight } from "lucide-react";
import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import {
  ApiError,
  api,
  type Bot,
  type BotTemplate,
  type Provider,
} from "../../lib/api";
import { Button } from "../../ui/Button";
import { defaultModel, nameTaken, parseChoice } from "./newState";

/** The Bot tab: a template, a name, a model; 「開始聊天」 makes the Bot and opens its chat. */
export function NewBotTab({
  bots,
  close,
  created,
}: {
  bots: Bot[];
  close: () => void;
  created: (id: number) => void;
}) {
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [typed, setTyped] = useState<string | null>(null);
  const [choice, setChoice] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError("讀不到範本"));
    api
      .providers()
      .then(setProviders)
      .catch(() => {});
  }, []);

  const label = templates.find((t) => t.id === chosen)?.label ?? "";
  const name = (typed ?? label).trim();
  const taken = nameTaken(bots, name);
  const fallback = defaultModel(providers);

  async function start() {
    setBusy(true);
    setError("");
    try {
      const bot = await api.createBot(name, chosen);
      const pick = parseChoice(choice);
      const main = pick
        ? { provider_id: pick.id, model: pick.model }
        : fallback && {
            provider_id: fallback.provider.id,
            model: fallback.model,
          };
      if (main)
        await api
          .setBotModels(bot.id, {
            main: { ...main, thinking: "auto" },
            fallbacks: [],
          })
          .catch(() => undefined);
      created(bot.id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "建不起來");
      setBusy(false);
    }
  }

  return (
    <>
      <ul className="new-tiles">
        {templates.map((t) => (
          <li key={t.id}>
            <button
              type="button"
              className={`new-tile${chosen === t.id ? " on" : ""}`}
              aria-pressed={chosen === t.id}
              onClick={() => setChosen(t.id)}
            >
              <BotFace face={t.face} scale={2.5} />
              <span>
                <b>{t.label}</b>
                <small>{t.description}</small>
              </span>
            </button>
          </li>
        ))}
      </ul>
      <label className="new-field">
        <span>名字</span>
        <input
          aria-label="名字"
          value={typed ?? label}
          maxLength={60}
          aria-invalid={taken}
          onChange={(e) => setTyped(e.target.value)}
        />
      </label>
      {taken ? (
        <p className="msg bad new-error">已經有叫 {name} 的 Bot</p>
      ) : null}
      <label className="new-field">
        <span>模型</span>
        <select
          aria-label="模型"
          value={choice}
          onChange={(e) => setChoice(e.target.value)}
        >
          <option value="">
            {fallback
              ? `跟預設一樣（${fallback.provider.name} · ${fallback.model}）`
              : "跟預設一樣（還沒有模型）"}
          </option>
          {providers.flatMap((p) =>
            p.models.map((m) => (
              <option key={`${p.id}|${m}`} value={`${p.id}|${m}`}>
                {p.name} · {m}
              </option>
            )),
          )}
        </select>
      </label>
      {error ? <p className="msg bad new-error">{error}</p> : null}
      <div className="new-foot">
        <span className="sub">建好直接開始聊天，其他設定之後在聊天裡改</span>
        <Button onClick={close}>取消</Button>
        <Button
          variant="primary"
          disabled={busy || name === "" || taken}
          onClick={() => void start()}
        >
          開始聊天
          <ArrowRight size={15} />
        </Button>
      </div>
    </>
  );
}
