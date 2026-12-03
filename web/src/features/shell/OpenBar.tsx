import { ShieldAlert } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { gateApi } from "../../lib/gateApi";
import { saving } from "../../ui/toastStore";
import "./openBar.css";
import { RowButton } from "../../ui/RowButton";

type Open = { id: number; name: string }[];

/**
 * A red bar across the top of every page while a Bot is in allow-all mode
 * (FR-gate-3). One click puts those Bots back on 「照規則」; it never expires.
 */
export function OpenBar() {
  const t = useT();
  const [open, setOpen] = useState<Open>([]);
  const read = useCallback(() => {
    gateApi
      .open()
      .then(setOpen)
      .catch(() => {});
  }, []);
  useEffect(read, [read]);
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "setting.changed" || e.kind.startsWith("bot.")) read();
      }),
    [read],
  );
  useEffect(() => {
    document.documentElement.toggleAttribute("data-open-bar", open.length > 0);
    return () => document.documentElement.removeAttribute("data-open-bar");
  }, [open.length]);
  if (open.length === 0) return null;

  async function back() {
    for (const b of open)
      await saving(() =>
        api.putBotSetting(String(b.id), "bot.permission_mode", "rules"),
      );
    read();
  }
  return (
    <div className="open-bar" role="status">
      <ShieldAlert size={16} aria-hidden="true" />
      <span>
        {t("shell.openBar", { names: open.map((b) => b.name).join("、") })}
      </span>
      <RowButton onClick={() => void back()}>
        {t("shell.openBarBack")}
      </RowButton>
    </div>
  );
}
