import { useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Provider } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { TextField } from "../../../ui/TextField";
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

  const set = p.has_key && !editing;
  return (
    <Section title={t("models.key.label")}>
      <FieldRow label={t("models.key.label")}>
        {set ? (
          <>
            <b>{t("models.key.set")}</b>
            <Button onClick={() => setEditing(true)}>
              {t("models.key.change")}
            </Button>
            <Button onClick={() => save({ clear_key: true })}>
              {t("models.key.clear")}
            </Button>
          </>
        ) : (
          <>
            <TextField
              type="password"
              autoComplete="off"
              aria-label={t("models.key.label")}
              value={key}
              placeholder={t("models.key.paste")}
              onChange={(e) => setKey(e.target.value)}
            />
            <Button
              variant="primary"
              disabled={!key.trim()}
              onClick={() => save({ key })}
            >
              {t("models.key.save")}
            </Button>
            {editing && (
              <Button onClick={() => setEditing(false)}>
                {t("common.cancel")}
              </Button>
            )}
          </>
        )}
      </FieldRow>
    </Section>
  );
}
