import { type ReactNode, useEffect } from "react";
import { api, type Bot } from "../../lib/api";
import { startEvents, stopEvents } from "../../lib/eventStream";
import { useRoute } from "../../lib/router";
import { applyTheme, isThemeChoice } from "../../theme/theme";
import { UpdateBanner } from "../pwa/UpdateBanner";
import { ChatShell, type RailSlots } from "./ChatShell";
import { ReconnectBar } from "./ReconnectBar";

export function Shell(props: {
  onLoggedOut: () => void;
  manage: (item: string, sub?: string) => ReactNode;
  chat: (bot: Bot, thread?: number, seq?: number) => ReactNode;
  rail: RailSlots;
  title: (bot: Bot, thread?: number) => ReactNode;
}) {
  const route = useRoute();
  useEffect(() => {
    startEvents();
    return stopEvents;
  }, []);
  useEffect(() => {
    api
      .getSetting("appearance.theme")
      .then((r) => applyTheme(isThemeChoice(r.value) ? r.value : "system"))
      .catch(() => {});
  }, []);
  return (
    <>
      <ReconnectBar />
      <UpdateBanner />
      {route.page === "manage" ? (
        props.manage(route.item, route.sub)
      ) : (
        <ChatShell
          view={route.view}
          botId={route.bot}
          threadId={route.thread}
          seq={route.seq}
          onLoggedOut={props.onLoggedOut}
          rail={props.rail}
          chat={props.chat}
          title={props.title}
        />
      )}
    </>
  );
}
