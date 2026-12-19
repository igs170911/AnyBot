import { Cpu, Plus } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Provider } from "../../../lib/api";
import { onServerEvent } from "../../../lib/eventStream";
import { AddServiceDialog } from "./AddServiceDialog";
import { ServiceRow } from "./ServiceRow";
import "./models.css";
import "./service.css";
import { Button } from "../../../ui/Button";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { Page } from "../../../ui/Page";
import { Skeleton } from "../../../ui/Skeleton";

/** `#/manage/models/<id>` opens that service (the error card's 看用量 goes there). */
export function ModelsPage({ sub }: { sub?: string }) {
  useT();
  const [list, setList] = useState<Provider[] | null>(null);
  const [open, setOpen] = useState<number | null>(Number(sub) || null);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState("");

  const reload = useCallback(async () => {
    try {
      setList(await api.providers());
      setError("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("models.loadFailed"));
    }
  }, []);

  useEffect(() => {
    if (sub) setOpen(Number(sub) || null);
  }, [sub]);

  useEffect(() => {
    void reload();
  }, [reload]);

  // another tab's chat may report a new allowance
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "provider.plan") void reload();
      }),
    [reload],
  );

  return (
    <Page
      kind="settings"
      title={t("manage.models")}
      actions={
        <Button onClick={() => setAdding(true)}>
          <Plus size={16} />
          {t("models.addService")}
        </Button>
      }
    >
      {error ? <ErrorNote text={error} retry={() => void reload()} /> : null}
      {list === null && !error ? <Skeleton rows={3} /> : null}
      {list?.length === 0 && <EmptyState icon={Cpu} text={t("models.empty")} />}
      {list && list.length > 0 && (
        <ul className="services">
          {list.map((p) => (
            <ServiceRow
              key={p.id}
              p={p}
              open={open === p.id}
              onToggle={() => setOpen(open === p.id ? null : p.id)}
              onChanged={reload}
            />
          ))}
        </ul>
      )}
      {adding && (
        <AddServiceDialog
          onClose={() => setAdding(false)}
          onAdded={() => {
            setAdding(false);
            void reload();
          }}
        />
      )}
    </Page>
  );
}
