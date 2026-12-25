import {
  MessageSquare,
  Moon,
  Plus,
  Search,
  SlidersHorizontal,
  Sun,
} from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { botHref } from "../../lib/botHref";
import { composing, isEnter, isEscape } from "../../lib/ime";
import { MOD } from "../../lib/modKey";
import { newThread } from "../../lib/newThread";
import { onOpenPalette } from "../../lib/paletteStore";
import { go, useRoute } from "../../lib/router";
import { applyTheme } from "../../theme/theme";
import {
  actionItems,
  botItems,
  GROUP_LABEL,
  type Icon,
  type Item,
} from "./items";
import { step } from "./match";
import { usePaletteData } from "./usePaletteData";
import "./palette.css";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";

const ICONS: Record<Icon, ReactNode> = {
  plus: <Plus size={16} />,
  settings: <SlidersHorizontal size={16} />,
  chat: <MessageSquare size={16} />,
  theme: <Moon size={16} />,
};

/** ⌘K (Ctrl+K elsewhere): a centred box to jump to a Bot, a conversation, or a setting. */
export function Palette() {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const route = useRoute();
  const listRef = useRef<HTMLDivElement>(null);

  const close = useCallback(() => setOpen(false), []);
  useEffect(() => {
    const fresh = () => {
      setQuery("");
      setAt(0);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || e.key.toLowerCase() !== "k") return;
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      e.preventDefault();
      fresh();
      setOpen((o) => !o);
    };
    document.addEventListener("keydown", onKey);
    const off = onOpenPalette(() => {
      fresh();
      setOpen(true);
    });
    return () => {
      document.removeEventListener("keydown", onKey);
      off();
    };
  }, []);

  const jump = useCallback((bot: number, thread: number, seq?: number) => {
    go(`#/chat/${bot}/${thread}${seq ? `/${seq}` : ""}`);
    setOpen(false);
  }, []);
  const data = usePaletteData(open, query, jump);

  const currentId = route.page === "chat" ? route.bot : undefined;
  const dark = document.documentElement.dataset.theme === "dark";
  const toggleTheme = () => {
    const next = dark ? "light" : "dark";
    applyTheme(next);
    void api.putSetting("appearance.theme", next).catch(() => {});
  };
  const items: Item[] = [
    ...botItems(data.bots, query, (b) => go(botHref(b))),
    ...data.threads,
    ...actionItems(data.bots, query, {
      current: data.bots.find((b) => b.id === currentId),
      go,
      newThread: (b) =>
        void newThread(
          b.id,
          route.page === "chat" ? route.thread : undefined,
        ).catch((e) => toast.problem(reasonOf(e))),
      toggleTheme,
      dark,
    }),
  ];
  const run = (item: Item | undefined) => {
    if (!item) return;
    setOpen(false);
    item.run();
  };
  const active = Math.min(at, Math.max(items.length - 1, 0));
  useEffect(() => {
    listRef.current
      ?.querySelector<HTMLElement>('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  });

  if (!open) return null;
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (composing(e)) return;
    if (isEscape(e)) {
      e.preventDefault();
      close();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setAt(step(active, e.key === "ArrowDown" ? 1 : -1, items.length));
    } else if (isEnter(e)) {
      e.preventDefault();
      run(items[active]);
    }
  };
  return (
    <div className="pal-scrim">
      <RowButton
        className="pal-bg"
        tabIndex={-1}
        aria-label={t("palette.close")}
        onClick={close}
      />
      <div
        className="pal"
        role="dialog"
        aria-label={t("palette.dialog")}
        onKeyDown={onKeyDown}
      >
        <div className="pal-input">
          <Search size={18} />
          <TextField
            ref={(el) => el?.focus()}
            role="combobox"
            aria-expanded="true"
            aria-controls="pal-list"
            aria-label={t("palette.search")}
            placeholder={t("palette.placeholder")}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setAt(0);
            }}
          />
          <kbd>esc</kbd>
        </div>
        <div className="pal-list" id="pal-list" role="listbox" ref={listRef}>
          <Rows
            items={items}
            active={active}
            setAt={setAt}
            run={run}
            bots={data.bots}
            dark={dark}
          />
          {items.length === 0 ? (
            <p className="pal-none">{t("palette.none")}</p>
          ) : null}
        </div>
        <footer className="pal-foot">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> {t("palette.hintPick")} <kbd>↵</kbd>{" "}
            {t("palette.hintOpen")}
          </span>
          <span>
            <kbd>{MOD}</kbd>
            <kbd>K</kbd> {t("palette.hintAnytime")}
          </span>
        </footer>
      </div>
    </div>
  );
}

function Rows(props: {
  items: Item[];
  active: number;
  setAt: (n: number) => void;
  run: (i: Item) => void;
  bots: Bot[];
  dark: boolean;
}) {
  const t = useT();
  const out: ReactNode[] = [];
  let last = "";
  props.items.forEach((item, i) => {
    if (item.group !== last) {
      last = item.group;
      out.push(
        <p className="pal-head" key={`h${item.group}`} role="presentation">
          {t(GROUP_LABEL[item.group])}
        </p>,
      );
    }
    out.push(
      <div
        key={item.key}
        role="option"
        tabIndex={-1}
        aria-selected={i === props.active}
        className="pal-row"
        onMouseMove={() => i !== props.active && props.setAt(i)}
        onClick={() => props.run(item)}
        onKeyDown={() => {}}
      >
        <span className="pal-icon">{iconOf(item, props.bots, props.dark)}</span>
        <span className="pal-label">{item.label}</span>
        <span className="pal-right">{item.right}</span>
      </div>,
    );
  });
  return <>{out}</>;
}

function iconOf(item: Item, bots: Bot[], dark: boolean): ReactNode {
  if (item.bot) return <ChatFace bot={item.bot} bots={bots} scale={1.5} />;
  if (item.Page) return <item.Page size={16} />;
  if (item.icon === "theme" && !dark) return <Moon size={16} />;
  if (item.icon === "theme") return <Sun size={16} />;
  if (item.icon) return ICONS[item.icon];
  return <MessageSquare size={16} />;
}
