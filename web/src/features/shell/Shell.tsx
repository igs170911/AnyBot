import {
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useState,
} from "react";
import { setLang } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import { startEvents, stopEvents } from "../../lib/eventStream";
import { usePresence } from "../../lib/presence";
import { go, useRoute } from "../../lib/router";
import { useSettingSync } from "../../lib/settingSync";
import { startShellNotices } from "../../lib/shell";
import { startTabAlert } from "../../lib/tabAlert";
import { applyLook, LOOKS, type LookName } from "../../theme/looks";
import { applyTheme, isThemeChoice } from "../../theme/theme";
import { PHONE, useMedia } from "../../ui/useMedia";
import { ChatShell } from "./ChatShell";
import { DiskBanner } from "./DiskBanner";
import { PhoneTabs } from "./PhoneTabs";
import { ReconnectBar } from "./ReconnectBar";
import { UpdateBanner } from "./UpdateBanner";

export function Shell(props: {
  onLoggedOut: () => void;
  /** 管理; `tabs` is the bar a phone has under its lists. */
  manage: (item: string, sub?: string, tabs?: ReactNode) => ReactNode;
  chat: (bot: Bot, thread?: number, seq?: number) => ReactNode;
  title: (bot: Bot, thread?: number) => ReactNode;
  page: (view: string, bots: Bot[]) => ReactNode;
}) {
  const route = useRoute();
  const phone = useMedia(PHONE);
  // only when AnyBot opens on no page in particular; going back to the Bot list later stays there
  const [landing, setLanding] = useState(
    () =>
      route.page === "chat" &&
      route.bot === undefined &&
      (route.view === "" || route.view === "chat"),
  );
  const landed = useCallback(() => setLanding(false), []);
  // before the lists inside are read (their effects run later): what happens in between is then an event, not lost
  useLayoutEffect(() => {
    startEvents();
    const stopAlert = startTabAlert();
    const stopNotices = startShellNotices();
    return () => {
      stopNotices();
      stopAlert();
      stopEvents();
    };
  }, []);
  useEffect(() => {
    // ⌘/Ctrl + , opens 管理, like the 「管理」 link at the bottom left (FR-set-1)
    const manage = (e: KeyboardEvent) => {
      // never while typing: an input method can send "," with a modifier
      if (e.isComposing || typing(e.target)) return;
      if (
        (e.metaKey || e.ctrlKey) &&
        !e.shiftKey &&
        !e.altKey &&
        e.key === ","
      ) {
        e.preventDefault();
        go("#/manage/bot");
      }
    };
    document.addEventListener("keydown", manage);
    return () => document.removeEventListener("keydown", manage);
  }, []);
  usePresence(route.page === "chat" ? route.thread : undefined);
  const looks = useCallback(() => {
    api
      .getSetting("appearance.theme")
      .then((r) => applyTheme(isThemeChoice(r.value) ? r.value : "system"))
      .catch(() => {});
    for (const name of Object.keys(LOOKS) as LookName[]) {
      api
        .getSetting(LOOKS[name].key)
        .then((r) => applyLook(name, r.value))
        .catch(() => {});
    }
    api
      .getSetting("appearance.language")
      .then((r) => setLang(String(r.value)))
      .catch(() => {});
  }, []);
  useEffect(looks, [looks]);
  // another tab changed the theme, a look or the language
  useSettingSync((c) => c.key.startsWith("appearance."), looks);
  return (
    <>
      <DiskBanner />
      <ReconnectBar />
      <UpdateBanner />
      {route.page === "manage" ? (
        props.manage(
          route.item,
          route.sub,
          phone && !(route.sub && OPENED.includes(route.item)) ? (
            <PhoneTabs on="more" />
          ) : null,
        )
      ) : (
        <ChatShell
          detail={Boolean(route.pageId || route.note || route.memoryMap)}
          tool={Boolean(route.flow)}
          view={route.view}
          botId={route.bot}
          threadId={route.thread}
          seq={route.seq}
          landing={landing}
          onLanded={landed}
          onLoggedOut={props.onLoggedOut}
          chat={props.chat}
          title={props.title}
          page={props.page}
        />
      )}
    </>
  );
}

/** Sections of 管理 whose `sub` is one thing opened from the list, not a part of the page. */
const OPENED = ["bot", "skills"];

/** Focus is in a box the user types into. */
function typing(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement
  );
}
