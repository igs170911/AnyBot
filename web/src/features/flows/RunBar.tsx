import { Hand, TriangleAlert } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import type { RunView } from "./runView";

/**
 * The strip at the top of the canvas: 「等你確認：…　繼續　停止」 while a run
 * waits (FR-wf-8), 「中斷了：停在「…」　接著跑　停止」 after AnyBot was
 * closed in the middle of one (FR-wf-17).
 */
export function RunBar({
  view,
  goOn,
  resume,
  stop,
}: {
  view: RunView;
  goOn: () => void;
  resume: () => void;
  stop: () => void;
}) {
  const t = useT();
  if (view.waiting !== null)
    return (
      <div className="fl-runbar waiting" role="status">
        <Hand size={16} aria-hidden="true" />
        <span>{t("flows.wait", { prompt: view.waiting })}</span>
        <Button variant="primary" size="sm" onClick={goOn}>
          {t("flows.go")}
        </Button>
        <Button size="sm" onClick={stop}>
          {t("flows.stop")}
        </Button>
      </div>
    );
  if (view.stoppedAt !== null)
    return (
      <div className="fl-runbar stopped" role="status">
        <TriangleAlert size={16} aria-hidden="true" />
        <span>{t("flows.stoppedAt", { card: view.stoppedAt })}</span>
        <Button variant="primary" size="sm" onClick={resume}>
          {t("flows.resume")}
        </Button>
        <Button size="sm" onClick={stop}>
          {t("flows.stop")}
        </Button>
      </div>
    );
  return null;
}
