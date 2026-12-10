import { AppWindow, Download, X } from "lucide-react";
import { useT } from "../../i18n";
import type { useInstall } from "../../lib/install";
import "./pwa.css";
import { RowButton } from "../../ui/RowButton";

export type Install = ReturnType<typeof useInstall>;

/** The dismissible card at the foot of the rail. */
export function InstallCard({ install }: { install: Install }) {
  const t = useT();
  if (!install.showCard) return null;
  return (
    <aside className="install-card" aria-label={t("pwa.card.label")}>
      <div className="install-head">
        <AppWindow size={14} aria-hidden="true" />
        <strong>{t("pwa.card.title")}</strong>
        <RowButton
          className="install-x"
          aria-label={t("pwa.card.later")}
          onClick={install.closeCard}
        >
          <X size={14} />
        </RowButton>
      </div>
      <p>{t("pwa.card.body")}</p>
      <RowButton className="install-go" onClick={() => void install.start()}>
        <Download size={14} aria-hidden="true" />
        {t("pwa.card.install")}
      </RowButton>
    </aside>
  );
}
