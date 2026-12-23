import { FolderOpen, Inbox, MessageCircle, Settings } from "lucide-react";
import { useT } from "../../i18n";
import { useNow, waitingCount } from "../../lib/nowStore";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import "./phone.css";

/** The phone's tab bar, on the pages that are a tab of it. */
export function PhoneTabs({ on }: { on: "now" | "chat" }) {
  const t = useT();
  const update = useUpdateAvailable();
  const waits = waitingCount(useNow().now);
  const mark = (tab: typeof on) =>
    tab === on ? { className: "on", "aria-current": "page" as const } : {};
  return (
    <nav className="ph-tabs" aria-label={t("shell.phone.tabs")}>
      <a href="#/now" {...mark("now")}>
        <Inbox size={22} />
        {t("now.title")}
        {waits > 0 ? <Dot label={t("now.badge", { n: waits })} /> : null}
      </a>
      <a href="#/" {...mark("chat")}>
        <MessageCircle size={22} />
        {t("shell.phone.chat")}
      </a>
      <a href="#/outputs">
        <FolderOpen size={22} />
        {t("shell.views.outputs")}
      </a>
      <a href="#/manage/bot">
        <Settings size={22} />
        {t("shell.manage")}
        {update ? <Dot label={t("update.dot")} /> : null}
      </a>
    </nav>
  );
}
