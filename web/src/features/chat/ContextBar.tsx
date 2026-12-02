import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";
import { type ContextInfo, loopApi } from "../../lib/loopApi";
import { Button } from "../../ui/Button";
import { reasonOf } from "../../ui/toastStore";
import "./loop.css";

/** How full the bar is: ok, getting long (the summary starts), or at the limit. */
export function levelOf(i: ContextInfo): "ok" | "long" | "full" {
  if (i.percent >= i.stop_pct) return "full";
  return i.percent >= i.start_pct ? "long" : "ok";
}

/**
 * 「對話長度」 above the chat: how much of the model's reading length the
 * conversation uses, and 「整理對話」 to summarise it now. `refresh` changes
 * whenever the length may have changed.
 */
export function ContextBar(props: {
  threadId: number;
  refresh: string;
  /** A turn is running; the summary then waits. */
  busy: boolean;
}) {
  useT();
  const { threadId, refresh, busy } = props;
  const [info, setInfo] = useState<ContextInfo | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let alive = true;
    loopApi
      .context(threadId, refresh)
      .then((i) => alive && setInfo(i))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [threadId, refresh]);
  if (!info) return null;
  const summarize = async () => {
    setWorking(true);
    setError("");
    try {
      await loopApi.summarize(threadId);
      setInfo(await loopApi.context(threadId));
    } catch (e) {
      setError(reasonOf(e));
    } finally {
      setWorking(false);
    }
  };
  return (
    <div className="ctx-bar" data-level={levelOf(info)}>
      <div className="chat-col ctx-row">
        <span className="ctx-label">{t("chat.msg.ctxLength")}</span>
        <div className="ctx-meter" aria-hidden="true">
          <i style={{ width: `${Math.min(100, info.percent)}%` }} />
        </div>
        <span className="ctx-pct">{info.percent}%</span>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy || working}
          onClick={summarize}
        >
          {working ? t("chat.msg.summarizing") : t("chat.msg.summarize")}
        </Button>
      </div>
      {error ? (
        <p className="ctx-error chat-col" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
