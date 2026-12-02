import { ShieldCheck, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type SandboxStatus } from "../../../lib/api";
import "./https.css";

/** 「指令沙盒」: whether commands are kept in, or 「這台沒有沙盒」 (FR-gate-19). */
export function SandboxCard() {
  const t = useT();
  const [status, setStatus] = useState<SandboxStatus | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    api
      .sandboxStatus()
      .then(setStatus)
      .catch(() => setFailed(true));
  }, []);

  return (
    <section className="card" data-testid="sandbox-card">
      <h3>{t("system.sandbox.title")}</h3>
      {failed && (
        <p className="error" role="alert">
          {t("system.sandbox.loadFailed")}
        </p>
      )}
      {status?.available && status.engine !== "none" && (
        <p className="row">
          <ShieldCheck size={18} aria-hidden="true" />
          <span>{t(`system.sandbox.${status.engine}`)}</span>
        </p>
      )}
      {status && !status.available && (
        <div className="net-warn" role="alert" data-testid="sandbox-missing">
          <TriangleAlert size={18} aria-hidden="true" />
          <div>
            <b>{t("system.sandbox.missing")}</b>
            <p>{t("system.sandbox.missingHint")}</p>
          </div>
        </div>
      )}
    </section>
  );
}
