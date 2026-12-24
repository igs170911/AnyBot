import { useT } from "../../../i18n";
import type { McpServer } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { ListRow } from "../../../ui/ListRow";
import { StatusPill } from "../../../ui/StatusPill";
import { APPS, type McpApp } from "./mcpApps";

/** 「連接 App」: the apps that need only a sign-in. */
export function AppsDialog({
  servers,
  onPick,
  onClose,
}: {
  servers: McpServer[];
  /** The app, and its connection when there is one that is not signed in. */
  onPick: (app: McpApp, id: number | undefined) => void;
  onClose: () => void;
}) {
  const t = useT();
  return (
    <Dialog
      title={t("mcp.connect")}
      onClose={onClose}
      footer={<Button onClick={onClose}>{t("common.close")}</Button>}
    >
      <p className="sub">{t("mcp.connectHint")}</p>
      <div className="mcp-apps">
        {APPS.map((app) => {
          const mine = servers.filter((s) => s.url === app.url);
          return (
            <ListRow
              key={app.key}
              icon={app.icon}
              title={app.label}
              meta={[t(`mcp.app.${app.key}`)]}
              status={
                mine.some((s) => s.signed_in) ? (
                  <StatusPill status="ok">{t("mcp.connected")}</StatusPill>
                ) : undefined
              }
              actions={
                mine.some((s) => s.signed_in) ? undefined : (
                  <Button
                    size="sm"
                    aria-label={t("mcp.connectOne", { name: app.label })}
                    onClick={() => onPick(app, mine[0]?.id)}
                  >
                    {t("mcp.connectShort")}
                  </Button>
                )
              }
            />
          );
        })}
      </div>
    </Dialog>
  );
}
