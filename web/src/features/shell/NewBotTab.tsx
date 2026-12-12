import { ArrowRight } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import {
  ApiError,
  api,
  type Bot,
  type BotTemplate,
  type Provider,
} from "../../lib/api";
import { isEnter } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { RowButton } from "../../ui/RowButton";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";
import { defaultModel, nameTaken, parseChoice } from "./newState";

/** The Bot tab: a template, a name (required), a model; 「開始聊天」 makes the Bot and opens its chat. */
export function NewBotTab({
  bots,
  close,
  created,
}: {
  bots: Bot[];
  close: () => void;
  created: (id: number) => void;
}) {
  const t = useT();
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [typed, setTyped] = useState("");
  const [choice, setChoice] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const nameRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    nameRef.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError(t("shell.new.loadFailed")));
    api
      .providers()
      .then(setProviders)
      .catch(() => {});
  }, [t]);

  // the person names it: a template's name ("空白") is only the hint, never the Bot's name
  const name = typed.trim();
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
      setError(e instanceof ApiError ? e.message : t("shell.new.createFailed"));
      setBusy(false);
    }
  }

  return (
    <>
      <ul className="new-tiles">
        {templates.map((tpl) => (
          <li key={tpl.id}>
            <RowButton
              className={`new-tile${chosen === tpl.id ? " on" : ""}`}
              aria-pressed={chosen === tpl.id}
              onClick={() => {
                setChosen(tpl.id);
                nameRef.current?.focus({ preventScroll: true });
              }}
            >
              <BotFace face={tpl.face} scale={2.5} />
              <span>
                <b>{tpl.label}</b>
                <small>{tpl.description}</small>
              </span>
            </RowButton>
          </li>
        ))}
      </ul>
      <div className="new-field">
        <span>{t("shell.new.name")}</span>
        <TextField
          ref={nameRef}
          aria-label={t("shell.new.name")}
          value={typed}
          placeholder={t("shell.new.namePlaceholder")}
          maxLength={60}
          aria-invalid={taken}
          onChange={(e) => setTyped(e.target.value)}
          onKeyDown={(e) => {
            if (isEnter(e) && !busy && name !== "" && !taken) {
              e.preventDefault();
              void start();
            }
          }}
        />
      </div>
      {taken ? (
        <p className="msg bad new-error">{t("shell.new.taken", { name })}</p>
      ) : null}
      <div className="new-field">
        <span>{t("shell.new.model")}</span>
        <Select
          label={t("shell.new.model")}
          value={choice}
          onChange={setChoice}
          options={[
            {
              value: "",
              label: fallback
                ? t("shell.new.modelDefault", {
                    model: `${fallback.provider.name} · ${fallback.model}`,
                  })
                : t("shell.new.modelNone"),
            },
            ...providers.flatMap((p) =>
              p.models.map((m) => ({
                value: `${p.id}|${m}`,
                label: `${p.name} · ${m}`,
              })),
            ),
          ]}
        />
      </div>
      {error ? <p className="msg bad new-error">{error}</p> : null}
      <div className="new-foot">
        <span className="sub">{t("shell.new.botHint")}</span>
        <Button onClick={close}>{t("shell.new.cancel")}</Button>
        <Button
          variant="primary"
          disabled={busy || name === "" || taken}
          onClick={() => void start()}
        >
          {t("shell.new.start")}
          <ArrowRight size={15} />
        </Button>
      </div>
    </>
  );
}
