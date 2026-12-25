/** An interactive answer block: model-written HTML in a sandboxed, network-less iframe. */
import { useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../../i18n";
import { Button } from "../../Button";
import { DiagramFrame } from "../diagram/Frame";
import { useThemeName } from "../diagram/tokens";
import { saveCsv, widgetCsv } from "./exportCsv";
import { buildSrcdoc, MESSAGE_TYPE, readVars, THEME_TYPE } from "./srcdoc";
import { useWidgetActions } from "./WidgetActions";
import "./widget.css";

export const MAX_HEIGHT = 2000;
export const MAX_TEXT = 2000;
/** A widget sends at most one message in this many milliseconds (a loop cannot flood the chat). */
export const SEND_GAP_MS = 1500;

/** Parts that are cards already: a frame around them would be a box in a box. */
const OWN_CARDS = /^\s*<ab-(hero|grid|stat)\b/;

export function Widget({ code }: { code: string }) {
  const t = useT();
  const [csv, setCsv] = useState<string | null>(null);
  const frame = useRef<HTMLIFrameElement>(null);
  const actions = useWidgetActions();
  const send = useRef(actions?.send);
  send.current = actions?.send;
  const [height, setHeight] = useState(0);
  const theme = useThemeName();
  // Built once per source: a theme change is posted in, never a reload.
  const srcdoc = useMemo(
    () => buildSrcdoc(code, readVars(), OWN_CARDS.test(code)),
    [code],
  );
  useEffect(() => {
    let last = Number.NEGATIVE_INFINITY;
    const onMessage = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const d = e.data as { type?: unknown; kind?: unknown } | null;
      if (!d || d.type !== MESSAGE_TYPE) return;
      if (d.kind === "height") {
        const h = Number((d as { h?: unknown }).h);
        if (Number.isFinite(h) && h >= 0)
          setHeight(Math.min(Math.ceil(h), MAX_HEIGHT));
      } else if (d.kind === "csv") {
        if (document.activeElement !== frame.current) return;
        const prepared = widgetCsv((d as { rows?: unknown }).rows);
        if (prepared) setCsv(prepared);
      } else if (d.kind === "send") {
        const text = (d as { text?: unknown }).text;
        if (typeof text !== "string") return;
        const s = text.trim();
        if (!s || s.length > MAX_TEXT) return;
        // only after the person clicked into the widget: a widget cannot take the focus by itself
        if (document.activeElement !== frame.current) return;
        if (e.timeStamp - last < SEND_GAP_MS) return;
        last = e.timeStamp;
        send.current?.(s);
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);
  useEffect(() => {
    if (theme === undefined) return;
    frame.current?.contentWindow?.postMessage(
      { type: THEME_TYPE, vars: readVars() },
      "*",
    );
  }, [theme]);
  return (
    <DiagramFrame
      kind="widget"
      code={code}
      lang="html"
      bare={OWN_CARDS.test(code)}
    >
      {() => (
        <>
          <iframe
            ref={frame}
            className="md-widget-frame"
            title="widget"
            sandbox="allow-scripts"
            srcDoc={srcdoc}
            style={height > 0 ? { height } : undefined}
          />
          {csv && (
            <div className="widget-download">
              <Button
                size="sm"
                onClick={() => {
                  saveCsv(csv);
                  setCsv(null);
                }}
              >
                {t("common.save")} CSV
              </Button>
              <Button variant="ghost" size="sm" onClick={() => setCsv(null)}>
                {t("common.cancel")}
              </Button>
            </div>
          )}
        </>
      )}
    </DiagramFrame>
  );
}
