import { useEffect, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import { ApiError, api, type BotTemplate } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
import { SetupNav } from "./SetupFrame";

/** Step 3: pick a template, name the Bot, and go to its chat. */
export function StepBot({
  back,
  finished,
}: {
  back: () => void;
  finished: (botId: number) => void;
}) {
  const t = useT();
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [typed, setTyped] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError(t("setup.templatesFailed")));
  }, [t]);

  const label = templates.find((x) => x.id === chosen)?.label ?? "";
  const name = (typed ?? label).trim();

  async function start() {
    setBusy(true);
    setError("");
    try {
      const bot = await api.createBot(name, chosen);
      await giveModel(bot.id);
      finished(bot.id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("setup.createFailed"));
      setBusy(false);
    }
  }

  return (
    <>
      <ul className="setup-tiles">
        {templates.map((x) => (
          <li key={x.id}>
            <RowButton
              className={chosen === x.id ? "setup-tile on" : "setup-tile"}
              aria-pressed={chosen === x.id}
              onClick={() => setChosen(x.id)}
            >
              <BotFace face={x.face} scale={3} />
              <span>{x.label}</span>
            </RowButton>
          </li>
        ))}
      </ul>
      <div className="field setup-name">
        <span>{t("setup.name")}</span>
        <TextField
          aria-label={t("setup.name")}
          value={typed ?? label}
          maxLength={60}
          onChange={(e) => setTyped(e.target.value)}
        />
      </div>
      {error && <p className="msg bad">{error}</p>}
      <SetupNav
        onBack={back}
        nextLabel={t("setup.startChat")}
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
