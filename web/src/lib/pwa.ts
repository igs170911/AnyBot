import { useSyncExternalStore } from "react";
import { createUpdateStore } from "./updateStore";

export const updates = createUpdateStore();

declare global {
  interface Window {
    /** For the browser tests: pretend a new version arrived. */
    __anybotPwa?: { offerUpdate: () => void };
  }
}

export function useUpdates() {
  return useSyncExternalStore(updates.subscribe, updates.get);
}

let registration: ServiceWorkerRegistration | undefined;
let asked = false;

/** Ask the waiting worker to take over; the page reloads once it has. */
export function applyUpdate() {
  asked = true;
  const waiting = registration?.waiting;
  if (waiting) waiting.postMessage({ type: "SKIP_WAITING" });
  else location.reload();
}

function watch(reg: ServiceWorkerRegistration) {
  // A worker that installs while another one controls the page is an update;
  // the very first install is not.
  const check = (w: ServiceWorker | null) => {
    if (w && navigator.serviceWorker.controller) updates.offer();
  };
  check(reg.waiting);
  reg.addEventListener("updatefound", () => {
    const w = reg.installing;
    w?.addEventListener("statechange", () => {
      if (w.state === "installed") check(w);
    });
  });
}

/** Register the worker. Only in a secure context (https or localhost); on plain http there is none. */
export function registerWorker() {
  window.__anybotPwa = { offerUpdate: () => updates.offer() };
  if (!window.isSecureContext || !("serviceWorker" in navigator)) return;
  navigator.serviceWorker.addEventListener("message", (e) => {
    const data = e.data as { type?: string; hash?: string } | null;
    if (data?.type === "GO" && data.hash) window.location.hash = data.hash;
  });
  let reloading = false;
  navigator.serviceWorker.addEventListener("controllerchange", () => {
    if (!asked || reloading) return;
    reloading = true;
    location.reload();
  });
  navigator.serviceWorker
    .register("/sw.js", { scope: "/" })
    .then((reg) => {
      registration = reg;
      watch(reg);
      // look for a new build when the person comes back to the tab
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState === "visible")
          reg.update().catch(() => {});
      });
    })
    .catch(() => {});
}
