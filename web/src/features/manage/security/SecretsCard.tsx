import { Plus, Search } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import { onServerEvent } from "../../../lib/eventStream";
import {
  type Secret,
  type SecretList,
  secretsApi,
} from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Segmented } from "../../../ui/Segmented";
import { DeleteSecretDialog } from "./DeleteSecretDialog";
import { SecretDialog } from "./SecretDialog";
import { SecretRow } from "./SecretRow";
import { filterSecrets, type Tab, tabs } from "./secrets";

/** 管理 › 安全 › 秘密: the list (values are never shown), add, edit, delete. */
export function SecretsCard({ onList }: { onList: (l: SecretList) => void }) {
  useT();
  const [list, setList] = useState<Secret[] | null>(null);
  const [bots, setBots] = useState<Bot[]>([]);
  const [tab, setTab] = useState<Tab>("all");
  const [query, setQuery] = useState("");
  const [error, setError] = useState("");
  const [editing, setEditing] = useState<Secret | "new" | null>(null);
  const [deleting, setDeleting] = useState<Secret | null>(null);

  const load = useCallback(async () => {
    try {
      const l = await secretsApi.list();
      setList(l.secrets);
      onList(l);
      setBots(await api.bots());
      setError("");
    } catch {
      setError(t("security.card.loadFailed"));
    }
  }, [onList]);

  useEffect(() => {
    load();
    // Another tab changed a secret: the activity log says so.
    return onServerEvent((e) => {
      if (e.kind === "secret") load();
    });
  }, [load]);

  function done() {
    setEditing(null);
    setDeleting(null);
    load();
  }

  const shown = list ? filterSecrets(list, tab, query) : [];
  return (
    <section className="card secrets">
      <div className="secrets-head">
        <h3>{t("security.card.title")}</h3>
        <Button variant="primary" size="sm" onClick={() => setEditing("new")}>
          <Plus size={14} />
          {t("security.card.add")}
        </Button>
      </div>
      <p className="sub">{t("security.card.blurb")}</p>
      <div className="secrets-bar">
        <Segmented
          label={t("security.card.kind")}
          value={tab}
          options={tabs()}
          onChange={setTab}
        />
        <label className="manage-search secrets-search">
          <Search size={15} />
          <input
            type="search"
            placeholder={t("security.card.search")}
            aria-label={t("security.card.search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {list && shown.length === 0 && (
        <div className="empty">
          {list.length === 0
            ? t("security.card.none")
            : t("security.card.noMatch")}
        </div>
      )}
      <ul className="secret-list">
        {shown.map((s) => (
          <SecretRow
            key={s.id}
            s={s}
            bots={bots}
            onEdit={() => setEditing(s)}
            onDelete={() => setDeleting(s)}
          />
        ))}
      </ul>
      {editing && (
        <SecretDialog
          secret={editing === "new" ? null : editing}
          bots={bots}
          onClose={() => setEditing(null)}
          onSaved={done}
        />
      )}
      {deleting && (
        <DeleteSecretDialog
          secret={deleting}
          onClose={() => setDeleting(null)}
          onDeleted={done}
        />
      )}
    </section>
  );
}
