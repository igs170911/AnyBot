import { RefreshCw, X } from "lucide-react";
import { useT } from "../../i18n";
import { applyUpdate, updates, useUpdates } from "../../lib/pwa";
import { bannerVisible } from "../../lib/updateStore";
import "./pwa.css";
import { RowButton } from "../../ui/RowButton";

export function UpdateBanner() {
  const t = useT();
  const state = useUpdates();
  if (!bannerVisible(state)) return null;
  return (
    <div className="update-banner" role="status">
      <RefreshCw size={15} aria-hidden="true" />
      <span>{t("pwa.update.new")}</span>
      <RowButton className="update-go" onClick={applyUpdate}>
        {t("pwa.update.go")}
      </RowButton>
      <RowButton
        className="update-x"
        aria-label={t("pwa.card.later")}
        onClick={updates.dismiss}
      >
        <X size={14} />
      </RowButton>
    </div>
  );
}
