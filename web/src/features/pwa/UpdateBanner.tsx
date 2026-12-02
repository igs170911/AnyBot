import { RefreshCw, X } from "lucide-react";
import { useT } from "../../i18n";
import { applyUpdate, updates, useUpdates } from "../../lib/pwa";
import { bannerVisible } from "../../lib/updateStore";
import "./pwa.css";

export function UpdateBanner() {
  const t = useT();
  const state = useUpdates();
  if (!bannerVisible(state)) return null;
  return (
    <div className="update-banner" role="status">
      <RefreshCw size={15} aria-hidden="true" />
      <span>{t("pwa.update.new")}</span>
      <button type="button" className="update-go" onClick={applyUpdate}>
        {t("pwa.update.go")}
      </button>
      <button
        type="button"
        className="update-x"
        aria-label={t("pwa.card.later")}
        onClick={updates.dismiss}
      >
        <X size={14} />
      </button>
    </div>
  );
}
