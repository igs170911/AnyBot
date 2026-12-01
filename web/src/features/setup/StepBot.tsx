import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { ApiError, api, type BotTemplate } from "../../lib/api";
import { SetupNav } from "./SetupFrame";

/** Step 3: pick a template, name the Bot, and go to its chat. */
export function StepBot({
  back,
  finished,
}: {
  back: () => void;
  finished: (botId: number) => void;
}) {
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [typed, setTyped] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError("讀不到範本"));
  }, []);

  const label = templates.find((t) => t.id === chosen)?.label ?? "";
  const name = (typed ?? label).trim();

  async function start() {
    setBusy(true);
    setError("");
    try {
      const bot = await api.createBot(name, chosen);
      await giveModel(bot.id);
      finished(bot.id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "建不起來");
      setBusy(false);
    }
  }

  return (
    <>
      <ul className="setup-tiles">
        {templates.map((t) => (
          <li key={t.id}>
            <button
              type="button"
              className={chosen === t.id ? "setup-tile on" : "setup-tile"}
              aria-pressed={chosen === t.id}
              onClick={() => setChosen(t.id)}
            >
              <BotFace face={t.face} scale={3} />
              <span>{t.label}</span>
            </button>
          </li>
        ))}
      </ul>
      <label className="field setup-name">
        <span>名字</span>
        <input
          value={typed ?? label}
          maxLength={60}
          onChange={(e) => setTyped(e.target.value)}
        />
      </label>
      {error && <p className="msg bad">{error}</p>}
      <SetupNav
        onBack={back}
        nextLabel="開始聊天"
        nextDisabled={busy || name === ""}
        onNext={start}
      />
    </>
  );
}

/** The first model of the first service that has one becomes the Bot's. */
async function giveModel(botId: number) {
  const all = await api.providers().catch(() => []);
  const p = all.find((x) => x.models.length > 0);
  const model = p?.models[0];
  if (!p || !model) return;
  await api
    .setBotModels(botId, {
      main: { provider_id: p.id, model, thinking: "auto" },
      fallbacks: [],
    })
    .catch(() => undefined);
}
