import { ExternalLink } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { onServerEvent } from "../../../lib/eventStream";
import { type Secret, secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { StatusPill } from "../../../ui/StatusPill";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

/** The command key `web_search` reads (crates/browser/src/search.rs `EXA_KEY_NAME`). */
export const EXA_KEY = "EXA_API_KEY";
export const EXA_KEYS_URL = "https://dashboard.exa.ai/api-keys";

/** The Exa key among the secrets, if one was saved. */
export function exaKeyOf(list: Secret[]): Secret | undefined {
  return list.find((s) => s.kind === "command_key" && s.name === EXA_KEY);
}

/** The Bots (not groups) that cannot use the key yet. */
export function botsWithout(key: Secret | undefined, bots: number[]): number[] {
  return bots.filter((id) => !key?.bots.includes(id));
}

/**
 * 管理 › 安全 › 網路搜尋: the Exa key behind web search, set or not, pasted
 * here; it is the same command key the secrets list shows, given to every Bot.
 */
export function SearchKeyCard() {
  useT();
  const [key, setKey] = useState<Secret | undefined>();
  const [bots, setBots] = useState<number[]>([]);
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState("");

  const load = useCallback(async () => {
    try {
      const [l, all] = await Promise.all([secretsApi.list(), api.bots()]);
      setKey(exaKeyOf(l.secrets));
      setBots(all.filter((b) => b.kind === "bot").map((b) => b.id));
    } catch {
      // the secrets card above says the list could not be read
    }
  }, []);

  useEffect(() => {
    load();
    return onServerEvent((e) => {
      if (e.kind === "secret") load();
    });
  }, [load]);

  const missing = botsWithout(key, bots);
  const allBots = [...new Set([...(key?.bots ?? []), ...bots])];

  async function save(change: { value?: string }) {
    const done = await saving(
      () =>
        key
          ? secretsApi.change(key.id, { ...change, bots: allBots })
          : secretsApi.add({
              kind: "command_key",
              name: EXA_KEY,
              env_name: EXA_KEY,
              hint: t("security.search.secretHint"),
              bots: allBots,
              value: change.value,
            }),
      t("security.search.label"),
    );
    if (done === undefined) return;
    setValue("");
    setEditing(false);
    await load();
  }

  const set = key !== undefined && !editing;
  return (
    <Section
      title={t("security.search.title")}
      label={t("security.search.title")}
      hint={t("security.search.hint")}
      action={
        <a
          className="btn sm"
          href={EXA_KEYS_URL}
          target="_blank"
          rel="noopener noreferrer"
        >
          {t("security.search.getKey")}
          <ExternalLink size={16} aria-hidden="true" />
        </a>
      }
    >
      <FieldRow label={t("security.search.label")}>
        {set ? (
          <>
            <StatusPill status="ok">{t("security.search.set")}</StatusPill>
            {missing.length > 0 ? (
              <>
                <span className="sub">
                  {t("security.search.someBots", { n: missing.length })}
                </span>
                <Button onClick={() => save({})}>
                  {t("security.search.allBots")}
                </Button>
              </>
            ) : null}
            <Button onClick={() => setEditing(true)}>
              {t("security.search.change")}
            </Button>
          </>
        ) : (
          <>
            <TextField
              type="password"
              autoComplete="off"
              aria-label={t("security.search.label")}
              value={value}
              placeholder={t("security.search.paste")}
              onChange={(e) => setValue(e.target.value)}
            />
            <Button
              variant="primary"
              disabled={!value.trim()}
              onClick={() => save({ value: value.trim() })}
            >
              {t("common.save")}
            </Button>
            {editing ? (
              <Button onClick={() => setEditing(false)}>
                {t("common.cancel")}
              </Button>
            ) : null}
          </>
        )}
      </FieldRow>
    </Section>
  );
}
