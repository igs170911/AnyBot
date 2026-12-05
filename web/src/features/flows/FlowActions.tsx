import { History, MessageSquare, Play, Square } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";

/** Top right: 執行紀錄, 聊天 (a Bot's chat beside the canvas, or not), and 執行 (停止 while a run is going) (FR-wf-1). */
export function FlowActions({
  going,
  log,
  chatting,
  chat,
  run,
  stop,
}: {
  going: boolean;
  log: () => void;
  chatting: boolean;
  chat: () => void;
  run: () => void;
  stop: () => void;
}) {
  const t = useT();
  return (
    <div className="fl-actions">
      <Button onClick={log}>
        <History size={16} aria-hidden="true" />
        {t("flows.runs")}
      </Button>
      <Button aria-pressed={chatting} onClick={chat}>
        <MessageSquare size={16} aria-hidden="true" />
        {t("flows.chat")}
      </Button>
      {going ? (
        <Button onClick={stop}>
          <Square size={16} aria-hidden="true" />
          {t("flows.stop")}
        </Button>
      ) : (
        <Button variant="primary" onClick={run}>
          <Play size={16} aria-hidden="true" />
          {t("flows.run")}
        </Button>
      )}
    </div>
  );
}
