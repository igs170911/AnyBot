import type { Bot } from "../../lib/api";
import { rank } from "./match";

export type Icon = "plus" | "settings" | "chat" | "cpu" | "sliders" | "theme";

/** One row of the palette. */
export type Item = {
  key: string;
  group: "bot" | "thread" | "action";
  label: string;
  /** Right-hand text (a status, or `<Bot> · <time>`). */
  right: string;
  bot?: Bot;
  icon?: Icon;
  run: () => void;
};

export const GROUP_LABEL: Record<Item["group"], string> = {
  bot: "Bot",
  thread: "對話",
  action: "動作與設定",
};

const RECENT_BOTS = 5;

/** Bots by name; with no query the most recently active few. */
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
      : rank(query, live, (b) => b.name);
  return shown.map((b) => ({
    key: `bot${b.id}`,
    group: "bot",
    label: b.name,
    right: b.kind === "group" ? "群組聊天" : "待命",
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
      label: "新增 Bot…",
      right: "",
      icon: "plus",
      run: () => a.go("#/manage/bot/new"),
    },
  ];
  const settings = (b: Bot): Item => ({
    key: `settings${b.id}`,
    group: "action",
    label: `${b.name}的設定`,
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
      label: "新對話",
      right: a.current.name,
      icon: "chat",
      run: () => a.current && a.newThread(a.current),
    });
  }
  if (q !== "") {
    for (const b of bots)
      if (!b.deleted && b.id !== a.current?.id) all.push(settings(b));
  }
  all.push(
    {
      key: "models",
      group: "action",
      label: "管理：模型",
      right: "",
      icon: "cpu",
      run: () => a.go("#/manage/models"),
    },
    {
      key: "system",
      group: "action",
      label: "管理：系統",
      right: "",
      icon: "sliders",
      run: () => a.go("#/manage/system"),
    },
    {
      key: "theme",
      group: "action",
      label: a.dark ? "切換淺色模式" : "切換深色模式",
      right: "",
      icon: "theme",
      run: a.toggleTheme,
    },
  );
  // With no query only a handful show; typing searches them all.
  if (q === "") return all.slice(0, 6);
  return rank(q, all, (i) => i.label);
}
