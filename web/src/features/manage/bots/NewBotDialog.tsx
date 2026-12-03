import { useEffect, useState } from "react";
import { BotFace } from "../../../avatar/BotFace";
import { t, useT } from "../../../i18n";
import { ApiError, api, type BotTemplate } from "../../../lib/api";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";
import { TileCard } from "../../../ui/TileCard";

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
    <Dialog
      title={t("bots.newBot")}
      label={t("bots.newBot")}
      onClose={close}
      confirm={{
        label: t("bots.create"),
        disabled: busy || !name.trim(),
        onClick: () => void create(),
      }}
    >
      <ul className="bot-grid small">
        {templates.map((tpl) => (
          <li key={tpl.id}>
            <TileCard
              name={tpl.label}
              selected={chosen === tpl.id}
              onClick={() => setChosen(tpl.id)}
            >
              <BotFace face={tpl.face} scale={3} />
            </TileCard>
          </li>
        ))}
      </ul>
      <FieldRow label={t("bots.name")} stacked>
        <TextField
          aria-label={t("bots.name")}
          value={name}
          maxLength={60}
          onChange={(e) => setName(e.target.value)}
        />
      </FieldRow>
      {error && <p className="msg bad">{error}</p>}
    </Dialog>
  );
}
