import type { LucideIcon } from "lucide-react";
import { type Key, t } from "../../i18n";
import type { Bot, BotNeed } from "../../lib/api";
import { MANAGE_PLACES, PAGES, type Place } from "../../lib/places";
import { rank } from "./match";

export type Icon = "plus" | "settings" | "chat" | "theme";

/** One row of the palette. */
export type Item = {
  key: string;
  group: "bot" | "thread" | "action";
  label: string;
  /** Right-hand text (a status, or `<Bot> · <time>`). */
  right: string;
  bot?: Bot;
  icon?: Icon;
  /** The picture of a page. */
  Page?: LucideIcon;
  run: () => void;
};

export const GROUP_LABEL: Record<Item["group"], Key> = {
  bot: "palette.group.bot",
  thread: "palette.group.thread",
  action: "palette.group.action",
};

const NEED_LABEL: Record<BotNeed, Key> = {
  waiting: "shell.dot.waiting",
  failed: "shell.dot.failed",
  unread: "shell.dot.unread",
  running: "shell.dot.running",
};

const RECENT_BOTS = 5;
/** The sections of 管理 listed before anything is typed. */
const SHOWN = ["models", "system"];

/** Name matches first, then description-only matches. */
function byNameThenDescription(query: string, bots: Bot[]): Bot[] {
  const named = rank(query, bots, (b) => b.name);
  const seen = new Set(named);
  const described = rank(query, bots, (b) => b.description).filter(
    (b) => !seen.has(b),
  );
  return [...named, ...described];
}

/** Bots by name or description; with no query the most recently active few. */
export function botItems(
  bots: Bot[],
  query: string,
  open: (b: Bot) => void,
): Item[] {
  const live = bots.filter((b) => !b.deleted);
  const shown =
    query.trim() === ""
      ? [...live]
          .sort((a, b) => (b.last_active_ms ?? 0) - (a.last_active_ms ?? 0))
          .slice(0, RECENT_BOTS)
      : byNameThenDescription(query, live);
  return shown.map((b) => ({
    key: `bot${b.id}`,
    group: "bot",
    label: b.name,
    right: b.state
      ? t(NEED_LABEL[b.state.need])
      : b.kind === "group"
        ? t("palette.botGroup")
        : t("palette.botIdle"),
    bot: b,
    run: () => open(b),
  }));
}

export type Actions = {
  current?: Bot;
  go: (hash: string) => void;
  newThread: (b: Bot) => void;
  toggleTheme: () => void;
  dark: boolean;
};

/** Settings and shortcuts, filtered by `query`; the current Bot's come first. */
export function actionItems(bots: Bot[], query: string, a: Actions): Item[] {
  const all: Item[] = [
    {
      key: "new-bot",
      group: "action",
      label: t("palette.item.newBot"),
      right: "",
      icon: "plus",
      run: () => a.go("#/manage/bot/new"),
    },
  ];
  const settings = (b: Bot): Item => ({
    key: `settings${b.id}`,
    group: "action",
    label: t("palette.item.settings", { name: b.name }),
    right: "",
    icon: "settings",
    run: () => a.go(`#/manage/bot/${b.id}`),
  });
  const q = query.trim();
  if (a.current) {
    all.push(settings(a.current));
    all.push({
      key: "new-thread",
      group: "action",
      label: t("palette.item.newThread"),
      right: a.current.name,
      icon: "chat",
      run: () => a.current && a.newThread(a.current),
    });
  }
  if (q !== "") {
    for (const b of bots)
      if (!b.deleted && b.id !== a.current?.id) all.push(settings(b));
  }
  const page = (p: Place, label: string): Item => ({
    key: `page-${p.href}`,
    group: "action",
    label,
    right: "",
    Page: p.Icon,
    run: () => a.go(p.href),
  });
  const manage = (p: Place) =>
    page(p, t("palette.item.manage", { name: t(p.label) }));
  if (q !== "") all.push(...PAGES.map((p) => page(p, t(p.label))));
  all.push(
    ...MANAGE_PLACES.filter((p) => q !== "" || SHOWN.includes(p.id)).map(
      manage,
    ),
    {
      key: "theme",
      group: "action",
      label: a.dark ? t("palette.item.light") : t("palette.item.dark"),
      right: "",
      icon: "theme",
      run: a.toggleTheme,
    },
  );
  // With no query only a handful show; typing searches them all.
  if (q === "") return all.slice(0, 6);
  return rank(q, all, (i) => i.label);
}
