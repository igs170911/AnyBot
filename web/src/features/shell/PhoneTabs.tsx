import { Ellipsis, FolderOpen, Inbox, MessageCircle } from "lucide-react";
import { useT } from "../../i18n";
import { useNow, waitingCount } from "../../lib/nowStore";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import "./phone.css";

export type PhoneTab = "now" | "bots" | "files" | "more";

/** The tab a page belongs to. */
export function tabOf(view: string): PhoneTab {
  if (view === "now") return "now";
  if (view === "" || view === "chat") return "bots";
  return view === "outputs" ? "files" : "more";
}

/** The phone's tab bar, under every page that is not a chat or one opened from a list. */
export function PhoneTabs({ on }: { on: PhoneTab }) {
  const t = useT();
  const update = useUpdateAvailable();
  const waits = waitingCount(useNow().now);
  const mark = (tab: PhoneTab) =>
    tab === on ? { className: "on", "aria-current": "page" as const } : {};
  return (
    <nav className="ph-tabs" aria-label={t("shell.phone.tabs")}>
      <a href="#/now" {...mark("now")}>
        <Inbox size={22} />
        {t("now.title")}
        {waits > 0 ? <Dot label={t("now.badge", { n: waits })} /> : null}
      </a>
      <a href="#/" {...mark("bots")}>
        <MessageCircle size={22} />
        {t("shell.phone.bots")}
      </a>
      <a href="#/outputs" {...mark("files")}>
        <FolderOpen size={22} />
        {t("shell.views.outputs")}
      </a>
      <a href="#/more" {...mark("more")}>
        <Ellipsis size={22} />
        {t("shell.phone.more")}
        {update ? <Dot label={t("update.dot")} /> : null}
      </a>
    </nav>
  );
}
