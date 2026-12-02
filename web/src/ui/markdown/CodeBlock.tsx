import { useEffect, useMemo, useState } from "react";
import { useT } from "../../i18n";
import { CopyButton } from "./CopyButton";
import { highlight, languageReady, loadLanguage } from "./highlight";

const COLLAPSE_AT = 20;
const SETTLE_MS = 150;

/** The same value, but only after it stopped changing for `ms` (never when !wait). */
function useSettled(value: string, wait: boolean, ms: number): string {
  const [settled, setSettled] = useState(wait ? "" : value);
  useEffect(() => {
    if (!wait) return;
    const t = window.setTimeout(() => setSettled(value), ms);
    return () => window.clearTimeout(t);
  }, [value, wait, ms]);
  return wait ? settled : value;
}

/**
 * A code frame. While `live` (the fence is still open during streaming) the
 * colouring waits until the text stopped growing for 150 ms.
 */
export function CodeBlock(props: {
  code: string;
  lang?: string;
  live?: boolean;
}) {
  const t = useT();
  const { code, lang, live = false } = props;
  const [open, setOpen] = useState(false);
  const settled = useSettled(code, live, SETTLE_MS);
  const [, bump] = useState(0);
  const ready = lang ? languageReady(lang) : false;
  useEffect(() => {
    if (!lang || ready) return;
    let alive = true;
    void loadLanguage(lang)
      .then(() => alive && bump((n) => n + 1))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [lang, ready]);
  const colored = useMemo(
    () => (settled === code && ready ? highlight(code, lang) : code),
    [settled, code, lang, ready],
  );
  const lines = code.split("\n").length;
  const collapsed = lines > COLLAPSE_AT && !open;
  return (
    <div className={collapsed ? "md-code collapsed" : "md-code"}>
      <div className="md-code-bar">
        <span className="md-code-lang">{lang ?? ""}</span>
        <CopyButton getText={() => code} />
      </div>
      <pre>
        <code>{colored}</code>
      </pre>
      {lines > COLLAPSE_AT && collapsed ? (
        <button
          type="button"
          className="md-expand"
          onClick={() => setOpen(true)}
        >
          {t("ui.md.expand", { lines })}
        </button>
      ) : null}
    </div>
  );
}
