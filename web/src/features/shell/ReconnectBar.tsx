import { useT } from "../../i18n";
import { useEvents } from "../../lib/eventStream";

export function ReconnectBar() {
  const t = useT();
  const { link } = useEvents();
  if (link !== "reconnecting") return null;
  return (
    <div className="reconnect" role="status">
      {t("shell.reconnecting")}
    </div>
  );
}
