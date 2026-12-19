import { Copy } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { humanBytes } from "../../../lib/activityState";
import { api, type Storage } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { toast } from "../../../ui/toastStore";
import "./storage.css";

/** 「資料放在哪」: the data folder and how much space each part takes. */
export function StorageCard() {
  const t = useT();
  const [data, setData] = useState<Storage | null>(null);
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => {
    setFailed(false);
    api
      .storage()
      .then((s) => {
        setData(s);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(load, [load]);
  const copy = async () => {
    if (data && (await copyText(data.path)))
      toast.saved(t("system.storage.copied"));
  };
  return (
    <div data-testid="storage-card">
      <Section
        title={t("system.storage.title")}
        hint={
          data
            ? t("system.storage.total", { size: humanBytes(data.total) })
            : undefined
        }
      >
        {failed ? (
          <ErrorNote text={t("system.storage.loadFailed")} retry={load} />
        ) : null}
        {!data && !failed ? <Skeleton rows={3} /> : null}
        {data ? (
          <>
            <FieldRow label={t("system.storage.path")}>
              <code className="storage-path" data-testid="storage-path">
                {data.path}
              </code>
              <IconButton
                icon={Copy}
                label={t("system.storage.copy")}
                onClick={() => void copy()}
              />
            </FieldRow>
            {data.parts.map((p) => (
              <div key={p.id} data-part={p.id}>
                <FieldRow label={t(`system.storage.${p.id}` as Key)}>
                  <span className="sub">
                    {humanBytes(p.bytes)}
                    {p.id === "logs" ? (
                      <>
                        {" · "}
                        <a href="/api/system/logs" download="anybot-logs.txt">
                          {t("system.storage.download")}
                        </a>
                      </>
                    ) : null}
                  </span>
                </FieldRow>
              </div>
            ))}
          </>
        ) : null}
      </Section>
    </div>
  );
}
