import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { t, useT } from "../../../i18n";
import { ApiError, api, type BotTemplate } from "../../../lib/api";
import { Button } from "../../../ui/Button";

export function NewBotDialog({
  close,
  created,
}: {
  close: () => void;
  created: (id: number) => void;
}) {
  useT();
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError(t("bots.templatesFailed")));
  }, []);

  async function create() {
    setBusy(true);
    setError("");
    try {
      created((await api.createBot(name.trim(), chosen)).id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("bots.createFailed"));
      setBusy(false);
    }
  }

  return (
    <div className="overlay">
      <div className="dialog" role="dialog" aria-label={t("bots.newBot")}>
        <h2>
          <Plus size={18} />
          {t("bots.newBot")}
        </h2>
        <div className="tiles">
          {templates.map((tpl) => (
            <button
              key={tpl.id}
              type="button"
              className={`tile small${chosen === tpl.id ? " on" : ""}`}
              aria-pressed={chosen === tpl.id}
              onClick={() => setChosen(tpl.id)}
            >
              <BotFace face={tpl.face} scale={3} />
              <span>{tpl.label}</span>
            </button>
          ))}
        </div>
        <label className="field">
          <span>{t("bots.name")}</span>
          <input
            value={name}
            maxLength={60}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        {error && <p className="msg bad">{error}</p>}
        <div className="actions">
          <Button onClick={close}>{t("bots.cancel")}</Button>
          <Button
            variant="primary"
            disabled={busy || !name.trim()}
            onClick={create}
          >
            {t("bots.create")}
          </Button>
        </div>
      </div>
    </div>
  );
}
