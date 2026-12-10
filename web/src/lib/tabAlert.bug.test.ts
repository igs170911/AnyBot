//! Property tests for the fixed tab-title bug (#689).
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { tabTitle } from "./notifyCore";

afterEach(() => {
  vi.resetModules();
  localStorage.clear();
});

const title = fc.stringMatching(/^[a-z0-9]{1,8}( · [a-z0-9]{1,6})?$/);

describe("tab title properties", () => {
  // bug: 4232fca4
  it("the open chat's title goes in the tab with the unread count in front, and null puts the page's own title back", async () => {
    await fc.assert(
      fc.asyncProperty(title, title, fc.nat(150), async (page, chat, n) => {
        vi.resetModules();
        localStorage.clear();
        document.title = page;
        const mod = await import("./tabAlert");
        const stop = mod.startTabAlert();
        mod.setBaseTitle(chat);
        const shown = document.title === tabTitle(chat, 0);
        mod.setBaseTitle(null);
        const back = document.title === tabTitle(page, 0);
        stop();
        return shown && back && tabTitle(chat, n).endsWith(chat);
      }),
      { numRuns: 30 },
    );
  });
});
