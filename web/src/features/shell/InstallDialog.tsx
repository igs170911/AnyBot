import { AppWindow, Share, X } from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import type { Install } from "./InstallCard";

function Sheet({
  title,
  close,
  phone,
  children,
}: {
  title: string;
  close: () => void;
  phone?: boolean;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <div className={`overlay${phone ? " sheet-wrap" : ""}`}>
      <div
        className={`dialog${phone ? " sheet" : ""}`}
        role="dialog"
        aria-label={title}
      >
        <h2>
          <AppWindow size={16} aria-hidden="true" />
          {title}
          <IconButton
            className="dialog-x"
            onClick={close}
            icon={X}
            label={t("pwa.close")}
          />
        </h2>
        {children}
      </div>
    </div>
  );
}

/** The instructions for the ways of installing that the page cannot trigger itself. */
export function InstallDialog({ install }: { install: Install }) {
  const t = useT();
  const { dialog, closeDialog } = install;
  if (!dialog) return null;
  if (dialog === "ios") {
    return (
      <Sheet title={t("pwa.ios.title")} close={closeDialog} phone>
        <ol className="steps">
          <li>
            {t("pwa.ios.share")}
            <Share size={14} aria-hidden="true" />
          </li>
          <li>{t("pwa.ios.add")}</li>
          <li>{t("pwa.ios.open")}</li>
        </ol>
        <p className="sub">{t("pwa.ios.note")}</p>
      </Sheet>
    );
  }
  if (dialog === "safari") {
    return (
      <Sheet title={t("pwa.app.title")} close={closeDialog}>
        <ol className="steps">
          <li>{t("pwa.safari.file")}</li>
          <li>{t("pwa.safari.dock")}</li>
          <li>{t("pwa.safari.open")}</li>
        </ol>
      </Sheet>
    );
  }
  if (dialog === "manual") {
    return (
      <Sheet title={t("pwa.app.title")} close={closeDialog}>
        <p>{t("pwa.manual.body")}</p>
      </Sheet>
    );
  }
  return (
    <Sheet title={t("pwa.https.title")} close={closeDialog}>
      <p className="sub">{t("pwa.https.body")}</p>
      <div className="actions">
        <Button
          onClick={() => {
            closeDialog();
            go("#/manage/system/https");
          }}
          variant="primary"
        >
          {t("pwa.https.go")}
        </Button>
      </div>
    </Sheet>
  );
}
