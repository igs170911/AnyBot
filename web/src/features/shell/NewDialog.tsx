import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { isEscape } from "../../lib/ime";
import { go } from "../../lib/router";
import { useFocusTrap } from "../../ui/useFocusTrap";
import { NewBotTab } from "./NewBotTab";
import { NewGroupTab } from "./NewGroupTab";
import "./newDialog.css";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";

export type NewKind = "bot" | "group";

/** 新增: one dialog with a Bot tab and a group-chat tab; both end in the new chat. */
export function NewDialog({
  start,
  bots,
  close,
  changed,
}: {
  start: NewKind;
  bots: Bot[];
  close: () => void;
  changed: () => void;
}) {
  const t = useT();
  const [tab, setTab] = useState<NewKind>(start);
  const box = useRef<HTMLDivElement>(null);
  useFocusTrap(box, true);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => isEscape(e) && close();
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, [close]);
  const created = (id: number) => {
    changed();
    close();
    go(`#/chat/${id}`);
  };
  return (
    <div className="overlay">
      <div
        className="dialog new-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t("shell.add")}
        ref={box}
      >
        <header className="new-head">
          <h2>{t("shell.add")}</h2>
          <IconButton
            onClick={close}
            icon={X}
            label={t("shell.newDialog.close")}
          />
        </header>
        <div className="new-tabs" role="tablist">
          {(
            [
              ["bot", "Bot"],
              ["group", t("shell.addGroupChat")],
            ] as const
          ).map(([id, label]) => (
            <RowButton
              className={tab === id ? "on" : ""}
              key={id}
              role="tab"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
            >
              {label}
            </RowButton>
          ))}
        </div>
        {tab === "bot" ? (
          <NewBotTab bots={bots} close={close} created={created} />
        ) : (
          <NewGroupTab bots={bots} close={close} created={created} />
        )}
      </div>
    </div>
  );
}
