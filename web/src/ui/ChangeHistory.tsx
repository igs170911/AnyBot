import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { getLang, useT } from "../i18n";
import { api, type Change } from "../lib/api";
import { onServerEvent } from "../lib/eventStream";
import { valueText, whatText, whoText } from "./historyText";
import { saving } from "./toastStore";
import "./history.css";

/**
 * 修改紀錄: what changed, when, by whom, from what to what, newest first;
 * each entry can be put back. `load` reads the list; `reverted` tells the
 * page to read its own values again.
 */
export function ChangeHistory({
  shown = false,
  load,
  reverted,
}: {
  /** Open from the start: the page was opened for this. */
  shown?: boolean;
  load: () => Promise<Change[]>;
  reverted: () => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(shown);
  const [list, setList] = useState<Change[] | null>(null);
  const [failed, setFailed] = useState(false);
  const read = useCallback(() => {
    load()
      .then((l) => {
        setList(l);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [load]);
  useEffect(() => {
    if (!open) return;
    read();
    return onServerEvent((e) => {
      if (e.kind === "setting.changed" || e.kind.startsWith("bot.")) read();
    });
  }, [open, read]);
  const put = async (c: Change) => {
    const ok = await saving(
      () => api.revertChange(c.seq, c.kind === "field" ? c.key : undefined),
      t("ui.history.restored", { what: whatText(c) }),
    );
    if (ok) {
      reverted();
      read();
    }
  };
  return (
    <section className="card history" data-testid="change-history">
      <button
        type="button"
        className="history-head"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {open ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
        <h3>{t("ui.history.title")}</h3>
      </button>
      {open && failed ? (
        <p className="msg bad">{t("ui.history.loadFailed")}</p>
      ) : null}
      {open && list?.length === 0 ? (
        <p className="sub">{t("ui.history.empty0")}</p>
      ) : null}
      {open && list && list.length > 0 ? (
        <ul className="history-list">
          {list.map((c) => (
            <li key={`${c.seq}-${c.key}`}>
              <div className="history-main">
                <b>{whatText(c)}</b>
                <span className="history-change">
                  {valueText(c.before, c.key)}
                  <span aria-hidden="true"> → </span>
                  <span className="sr-only">{t("ui.history.to")}</span>
                  {valueText(c.after, c.key)}
                </span>
                <span className="sub">
                  {new Date(c.at_ms).toLocaleString(getLang())} ·{" "}
                  {whoText(c.actor)}
                </span>
              </div>
              {c.restorable ? (
                <button
                  type="button"
                  className="icon-btn"
                  title={t("ui.history.restore")}
                  aria-label={t("ui.history.restoreWhat", {
                    what: whatText(c),
                  })}
                  onClick={() => void put(c)}
                >
                  <RotateCcw size={15} />
                </button>
              ) : null}
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
