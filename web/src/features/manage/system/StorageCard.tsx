import { Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { humanBytes } from "../../../lib/activityState";
import { api, type Storage } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { toast } from "../../../ui/toastStore";
import "./storage.css";

/** 「資料放在哪」: the data folder and how much space each part takes. */
export function StorageCard() {
  const t = useT();
  const [data, setData] = useState<Storage | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    api
      .storage()
      .then(setData)
      .catch(() => setFailed(true));
  }, []);
  const copy = async () => {
    if (data && (await copyText(data.path)))
      toast.saved(t("system.storage.copied"));
  };
  return (
    <section className="card" data-testid="storage-card">
      <h3>{t("system.storage.title")}</h3>
      {failed ? (
        <p className="msg bad">{t("system.storage.loadFailed")}</p>
      ) : null}
      {data ? (
        <>
          <div className="row storage-path">
            <span className="sub">{t("system.storage.path")}</span>
            <code data-testid="storage-path">{data.path}</code>
            <button
              type="button"
              className="icon-btn"
              title={t("system.storage.copy")}
              aria-label={t("system.storage.copy")}
              onClick={() => void copy()}
            >
              <Copy size={15} />
            </button>
          </div>
          <ul className="storage-parts">
            {data.parts.map((p) => (
              <li key={p.id} data-part={p.id}>
                <span>{t(`system.storage.${p.id}` as Key)}</span>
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
              </li>
            ))}
          </ul>
          <p className="sub">
            {t("system.storage.total", { size: humanBytes(data.total) })}
          </p>
        </>
      ) : null}
    </section>
  );
}
