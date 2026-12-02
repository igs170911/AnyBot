import { KeyRound } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Provider } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { saving } from "../../../ui/toastStore";

/** The key of a saved service: shown as set or not, never its value. */
export function KeyRow({
  p,
  onChanged,
}: {
  p: Provider;
  onChanged: () => Promise<void>;
}) {
  useT();
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState("");

  async function save(change: { key?: string; clear_key?: boolean }) {
    const saved = await saving(() =>
      api.updateProvider(p.id, {
        name: p.name,
        protocol: p.protocol,
        base_url: p.base_url,
        ...change,
      }),
    );
    if (saved === undefined) return;
    setKey("");
    setEditing(false);
    await onChanged();
  }

  if (p.has_key && !editing) {
    return (
      <div className="key-row">
        <KeyRound size={15} />
        <span>{t("models.key.label")}</span>
        <b>{t("models.key.set")}</b>
        <Button onClick={() => setEditing(true)}>
          {t("models.key.change")}
        </Button>
        <Button onClick={() => save({ clear_key: true })}>
          {t("models.key.clear")}
        </Button>
      </div>
    );
  }
  return (
    <div className="key-row">
      <KeyRound size={15} />
      <label>
        <span>{t("models.key.label")}</span>
        <input
          type="password"
          autoComplete="off"
          value={key}
          placeholder={t("models.key.paste")}
          onChange={(e) => setKey(e.target.value)}
        />
      </label>
      <Button
        variant="primary"
        disabled={!key.trim()}
        onClick={() => save({ key })}
      >
        {t("models.key.save")}
      </Button>
      {editing && (
        <Button onClick={() => setEditing(false)}>{t("common.cancel")}</Button>
      )}
    </div>
  );
}
