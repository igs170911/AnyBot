import { api } from "../../../lib/api";

/** Where the page lives after a restart: the same page, on the port and address now saved. */
export function addressAfter(
  here: { protocol: string; hostname: string; port: string; hash: string },
  port: number,
): string {
  const same = here.port === String(port) || (!here.port && port === 80);
  return same ? "" : `${here.protocol}//${here.hostname}:${port}/${here.hash}`;
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/**
 * Ask for a restart (or what restarts it: `ask`, e.g. installing an update),
 * then come back: on the same port the page reloads once the server answers
 * again; on a new port it goes to the new address.
 */
export async function restartAndReturn(
  go: (url: string) => void,
  reload: () => void,
  pause = wait,
  ask: () => Promise<unknown> = api.restart,
) {
  const port = Number((await api.getSetting("server.port")).value);
  await ask();
  const next = addressAfter(window.location, port);
  if (next) {
    // the old server needs a moment to let go of the folder first
    await pause(1500);
    go(next);
    return;
  }
  await waitForReturn(reload, pause);
}

/** Reload the page once the server answers again (a restart on the same port). */
export async function waitForReturn(reload: () => void, pause = wait) {
  for (let i = 0; i < 60; i++) {
    await pause(500);
    try {
      await api.authState();
      reload();
      return;
    } catch {
      // still starting
    }
  }
  reload();
}
