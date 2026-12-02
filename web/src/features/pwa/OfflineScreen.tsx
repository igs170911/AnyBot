import { RefreshCw, WifiOff } from "lucide-react";
import { useState } from "react";
import "./pwa.css";

/** The page loaded (from the app's own copy) but the host does not answer. */
export function OfflineScreen({ retry }: { retry: () => Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const again = () => {
    setBusy(true);
    retry().finally(() => setBusy(false));
  };
  return (
    <main className="offline">
      <WifiOff size={36} aria-hidden="true" />
      <h1>連不到主機</h1>
      <p>
        {window.location.hostname}{" "}
        現在沒有回應。可能主機關機了，或手機不在同一個網路。
      </p>
      <button
        type="button"
        className="offline-retry"
        disabled={busy}
        onClick={again}
      >
        <RefreshCw size={14} aria-hidden="true" />
        {busy ? "連線中…" : "再試一次"}
      </button>
    </main>
  );
}
