import {
  ArrowLeft,
  ArrowRight,
  Layers,
  LogIn,
  RotateCw,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { LiveState, LiveTab } from "../../lib/browserLive";
import { codedText } from "../../lib/codedText";
import type { LiveInput } from "../../lib/liveInput";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { MENU, MenuItem, MenuSep } from "../../ui/Menu";
import { TextField } from "../../ui/TextField";
import { usePlacement } from "../../ui/usePlacement";

/** The tab list: one line per tab to show it, and a ✕ to close it. */
function TabList({
  tabs,
  drive,
  anchor,
  close,
  ownWindow,
}: {
  tabs: LiveTab[];
  drive: (input: LiveInput) => void;
  anchor: React.RefObject<HTMLElement | null>;
  close: () => void;
  ownWindow?: () => void;
}) {
  const t = useT();
  const pop = usePlacement<HTMLDivElement>(true, anchor, { align: "end" });
  useEffect(() => {
    const away = (e: PointerEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !anchor.current?.contains(n)) close();
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && close();
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [pop, anchor, close]);
  return (
    <div
      ref={pop}
      className={`${MENU} live-tabs`}
      role="menu"
      aria-label={t("threads.live.bar.tabsList")}
    >
      {tabs.map((tab) => (
        <div key={tab.id} className="live-tab">
          <MenuItem
            icon={Layers}
            label={tab.title || tab.url || t("threads.live.bar.untitled")}
            title={tab.url}
            end={tab.current ? "●" : undefined}
            onSelect={() => {
              drive({ type: "tab", op: "switch", id: tab.id });
              close();
            }}
          />
          <IconButton
            icon={X}
            label={`${t("threads.live.bar.closeTab")}：${tab.title || tab.url}`}
            onClick={() => drive({ type: "tab", op: "close", id: tab.id })}
          />
        </div>
      ))}
      {ownWindow ? (
        <>
          <MenuSep />
          <MenuItem
            icon={LogIn}
            label={t("threads.live.ownWindow")}
            onSelect={() => {
              ownWindow();
              close();
            }}
          />
        </>
      ) : null}
    </div>
  );
}

/**
 * Above the picture of the Bot's browser: back, forward, reload, the address (Enter goes there, after the
 * same permission question the Bot's own open has; when it is not opened, the reason shows under the bar) and the
 * tabs of the conversation. Any of it takes the tab over.
 */
export function BrowserToolbar({
  state,
  drive,
  ownWindow,
}: {
  state: LiveState;
  drive: (input: LiveInput) => void;
  /** 「在我的電腦上開這頁，我自己登入」 (#550), last in the menu, where it can be done. */
  ownWindow?: () => void;
}) {
  const t = useT();
  const [typing, setTyping] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const tabs = state.tabs ?? [];
  const nav = (op: "back" | "forward" | "reload") => () =>
    drive({ type: "nav", op });
  return (
    <>
      <div className="live-bar">
        <IconButton
          icon={ArrowLeft}
          label={t("threads.live.bar.back")}
          onClick={nav("back")}
        />
        <IconButton
          icon={ArrowRight}
          label={t("threads.live.bar.forward")}
          onClick={nav("forward")}
        />
        <IconButton
          icon={RotateCw}
          label={t("threads.live.bar.reload")}
          onClick={nav("reload")}
        />
        <form
          className="live-address"
          onSubmit={(e) => {
            e.preventDefault();
            if (typing?.trim()) drive({ type: "nav", op: "go", url: typing });
            setTyping(null);
          }}
        >
          <TextField
            aria-label={t("threads.live.bar.address")}
            value={typing ?? state.url ?? ""}
            title={state.title}
            onChange={(e) => setTyping(e.target.value)}
            onFocus={(e) => e.target.select()}
            onBlur={() => setTyping(null)}
          />
        </form>
        <Button
          ref={anchor}
          variant="ghost"
          size="sm"
          aria-haspopup="menu"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <Layers size={16} aria-hidden="true" />
          {t("threads.live.bar.tabs", { n: tabs.length })}
        </Button>
        {open ? (
          <TabList
            tabs={tabs}
            drive={drive}
            anchor={anchor}
            close={() => setOpen(false)}
            ownWindow={ownWindow}
          />
        ) : null}
      </div>
      {state.refused ? <ErrorNote text={codedText(state.refused)} /> : null}
    </>
  );
}
