import { useEffect } from "react";
import { api } from "../api";
import { startEvents, stopEvents } from "../events";
import { ManageShell } from "../manage/ManageShell";
import { useRoute } from "../router";
import { applyTheme, isThemeChoice } from "../theme/theme";
import { ChatShell } from "./ChatShell";
import { ReconnectBar } from "./ReconnectBar";

export function Shell(_: { onLoggedOut: () => void }) {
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
        <ManageShell item={route.item} />
      ) : (
        <ChatShell view={route.view} />
      )}
    </>
  );
}
