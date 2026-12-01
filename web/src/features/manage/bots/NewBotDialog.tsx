import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { ApiError, api, type BotTemplate } from "../../../lib/api";

export function NewBotDialog({
  close,
  created,
}: {
  close: () => void;
  created: (id: number) => void;
}) {
  const [templates, setTemplates] = useState<BotTemplate[]>([]);
  const [chosen, setChosen] = useState("blank");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .botTemplates()
      .then(setTemplates)
      .catch(() => setError("讀不到範本"));
  }, []);

  async function create() {
    setBusy(true);
    setError("");
    try {
      created((await api.createBot(name.trim(), chosen)).id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "建不起來");
      setBusy(false);
    }
  }

  return (
    <div className="overlay">
      <div className="dialog" role="dialog" aria-label="新 Bot">
        <h2>
          <Plus size={18} />新 Bot
        </h2>
        <div className="tiles">
          {templates.map((t) => (
            <button
              key={t.id}
              type="button"
              className={`tile small${chosen === t.id ? " on" : ""}`}
              aria-pressed={chosen === t.id}
              onClick={() => setChosen(t.id)}
            >
              <BotFace face={t.face} scale={3} />
              <span>{t.label}</span>
            </button>
          ))}
        </div>
        <label className="field">
          <span>名字</span>
          <input
            value={name}
            maxLength={60}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        {error && <p className="msg bad">{error}</p>}
        <div className="actions">
          <button type="button" className="btn" onClick={close}>
            取消
          </button>
          <button
            type="button"
            className="btn primary"
            disabled={busy || !name.trim()}
            onClick={create}
          >
            建立
          </button>
        </div>
      </div>
    </div>
  );
}
