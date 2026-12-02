import { RefreshCw, X } from "lucide-react";
import { applyUpdate, updates, useUpdates } from "../../lib/pwa";
import { bannerVisible } from "../../lib/updateStore";
import "./pwa.css";

export function UpdateBanner() {
  const state = useUpdates();
  if (!bannerVisible(state)) return null;
  return (
    <div className="update-banner" role="status">
      <RefreshCw size={15} aria-hidden="true" />
      <span>有新版本</span>
      <button type="button" className="update-go" onClick={applyUpdate}>
        點一下重新整理
      </button>
      <button
        type="button"
        className="update-x"
        aria-label="先不要"
        onClick={updates.dismiss}
      >
        <X size={14} />
      </button>
    </div>
  );
}
