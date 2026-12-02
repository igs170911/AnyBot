import { RefreshCw, WifiOff } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import "./pwa.css";

/** The page loaded (from the app's own copy) but the host does not answer. */
export function OfflineScreen({ retry }: { retry: () => Promise<void> }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const again = () => {
    setBusy(true);
    retry().finally(() => setBusy(false));
  };
  return (
    <main className="offline">
      <WifiOff size={36} aria-hidden="true" />
      <h1>{t("pwa.offline.title")}</h1>
      <p>{t("pwa.offline.body", { host: window.location.hostname })}</p>
      <button
        type="button"
        className="offline-retry"
        disabled={busy}
        onClick={again}
      >
        <RefreshCw size={14} aria-hidden="true" />
        {busy ? t("pwa.offline.busy") : t("pwa.offline.retry")}
      </button>
    </main>
  );
}
