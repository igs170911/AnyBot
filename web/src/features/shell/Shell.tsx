import { type ReactNode, useEffect } from "react";
import { api } from "../../lib/api";
import { startEvents, stopEvents } from "../../lib/eventStream";
import { useRoute } from "../../lib/router";
import { applyTheme, isThemeChoice } from "../../theme/theme";
import { ChatShell } from "./ChatShell";
import { ReconnectBar } from "./ReconnectBar";

export function Shell(props: {
  onLoggedOut: () => void;
  manage: (item: string, sub?: string) => ReactNode;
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
      {route.page === "manage" ? (
        props.manage(route.item, route.sub)
      ) : (
        <ChatShell view={route.view} />
      )}
    </>
  );
}
