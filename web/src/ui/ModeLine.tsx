import { ShieldCheck } from "lucide-react";
import { t, useT } from "../i18n";
import type { BotSettings } from "../lib/api";
import "./line.css";

/**
 * The permission mode of a Bot, read only (FR-gate-1): it is changed only in
 * 管理 › Bot, so this shows the mode and where to change it.
 */
export function ModeLine({
  id,
  settings,
  onLeave,
}: {
  id: number;
  settings: BotSettings;
  onLeave?: () => void;
}) {
  useT();
  const raw = String(settings["bot.permission_mode"]?.value ?? "rules");
  const mode = raw === "ask_all" || raw === "allow_all" ? raw : "rules";
  return (
    <div className="line" data-mode={mode}>
      <span className="with-icon">
        <ShieldCheck size={16} />
        {t("gate.mode.drawerTitle")}
      </span>
      <span className="mode-line">
        <b>{t(`gate.mode.${mode}`)}</b>
        <a href={`#/manage/bot/${id}`} onClick={onLeave}>
          {t("gate.mode.drawerLink")}
        </a>
      </span>
    </div>
  );
}
