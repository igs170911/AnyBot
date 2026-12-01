import { useSyncExternalStore } from "react";

/** Hash routes: `#/` is the chat shell, `#/manage/<item>[/<sub>]` the settings. */
export type Route =
  | { page: "chat"; view: string }
  | { page: "manage"; item: string; sub?: string };

export function parseRoute(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean);
  if (parts[0] === "manage")
    return { page: "manage", item: parts[1] ?? "bot", sub: parts[2] };
  return { page: "chat", view: parts[0] ?? "" };
}

function subscribe(cb: () => void) {
  window.addEventListener("hashchange", cb);
  return () => window.removeEventListener("hashchange", cb);
}

const snapshot = () => window.location.hash;

export function useRoute(): Route {
  return parseRoute(useSyncExternalStore(subscribe, snapshot));
}

export function go(hash: string) {
  window.location.hash = hash;
}
