import { useRef } from "react";
import { useT } from "../../i18n";
import { browserLiveApi, type LiveFrame } from "../../lib/browserLive";
import { Button } from "../../ui/Button";

/** The tab's picture; while the person drives, clicks, the wheel and keys go to the tab. */
export function Shot({
  threadId,
  frame,
  taken,
}: {
  threadId: number;
  frame: LiveFrame;
  taken: boolean;
}) {
  const t = useT();
  const img = useRef<HTMLImageElement>(null);
  /** Where on the page a mouse event happened (the picture is scaled). */
  const at = (e: { clientX: number; clientY: number }) => {
    const r = img.current?.getBoundingClientRect();
    if (!r || r.width === 0) return { x: 0, y: 0 };
    return {
      x: ((e.clientX - r.left) * frame.w) / r.width,
      y: ((e.clientY - r.top) * frame.h) / r.height,
    };
  };
  const send = (input: Parameters<typeof browserLiveApi.send>[1]) =>
    void browserLiveApi.send(threadId, input).catch(() => undefined);
  const picture = (
    <img
      ref={img}
      className="live-shot"
      alt={t("threads.live.alt")}
      src={`data:image/jpeg;base64,${frame.data}`}
      width={frame.w || undefined}
      height={frame.h || undefined}
    />
  );
  if (!taken) return picture;
  return (
    <Button
      variant="ghost"
      className="live-drive"
      aria-label={t("threads.live.driveLabel")}
      onClick={(e) => send({ type: "click", ...at(e) })}
      onWheel={(e) =>
        send({ type: "wheel", ...at(e), dx: e.deltaX, dy: e.deltaY })
      }
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        e.preventDefault();
        send({ type: "key", key: e.key });
      }}
    >
      {picture}
    </Button>
  );
}
