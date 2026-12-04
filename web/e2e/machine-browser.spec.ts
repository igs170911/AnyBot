import { readdirSync, readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import {
  freshDir,
  joinHand,
  startServer,
  type TestServer,
} from "./machineHelpers";

/**
 * The browser of a hand (#125): the page it opens and the password it types
 * are asked of the host's gate, and the secret goes over once. The fake
 * second computer is another `anybot` in its own data folder.
 */
test.describe.configure({ mode: "serial" });

const PW = "Hand-fill-e2e-pass-91";
const PAGE = `<!doctype html><html><head><meta charset="utf-8"><title>Hand site</title></head><body>
<form onsubmit="return false"><label>Email <input id="u" name="email" autocomplete="username"></label>
<label>Password <input id="p" type="password" name="pw" autocomplete="current-password"></label></form></body></html>`;

let server: TestServer;

test.beforeAll(async () => {
  server = await startServer(freshDir("e2e-hand-browser-host"));
});

test.afterAll(async () => {
  await server.stop();
});

async function site() {
  const web = createServer((_q, res) => {
    res.setHeader("Content-Type", "text/html");
    res.end(PAGE);
  });
  await new Promise<void>((r) => web.listen(0, "127.0.0.1", r));
  const { port } = web.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/login`,
    stop: () => {
      web.closeAllConnections();
      return new Promise<void>((r) => web.close(() => r()));
    },
  };
}

const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

/** Every file under `dir` (not the browser's own profile) that holds `text`. */
function filesWith(dir: string, text: string): string[] {
  const hits: string[] = [];
  for (const name of readdirSync(dir)) {
    const p = path.join(dir, name);
    if (name === "browser") continue;
    if (statSync(p).isDirectory()) hits.push(...filesWith(p, text));
    else if (readFileSync(p).includes(text)) hits.push(p);
  }
  return hits;
}

// FR-mach-23, FR-sec-18
test("the_hand_browser_asks_the_host_gate_for_every_page_and_the_password_goes_over_once", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  const handDir = freshDir("e2e-hand-browser-hand");
  const hand = await joinHand(ctx, server.url, handDir);
  const web = await site();
  try {
    const machines = (await (
      await ctx.request.get("/api/machines")
    ).json()) as {
      machines: { id: number; is_host: boolean }[];
    };
    const machine = String(machines.machines.find((m) => !m.is_host)?.id);
    const made = await ctx.request.post("/api/secrets", {
      data: {
        kind: "login",
        name: "手腳站",
        bots: [],
        hint: "",
        fields: { sites: ["127.0.0.1"], username: "me", password: PW },
      },
    });
    expect(made.ok(), await made.text()).toBeTruthy();
    const secret = ((await made.json()) as { secret: { id: number } }).secret
      .id;
    const svc = await loopService((_s, n): Move => {
      if (n === 0)
        return {
          call: [
            {
              name: "browser",
              args: { action: "open", url: web.url, machine },
            },
          ],
        };
      if (n === 1)
        return {
          call: [
            {
              name: "browser",
              args: { action: "type", secret, field: "password", machine },
            },
          ],
        };
      return { say: "手腳上的登入填好了。" };
    });
    const bot = await loopBot(ctx, "手腳瀏覽器", svc, {
      "bot.tools.browser": true,
      "bot.permission_mode": "rules",
    });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("到手腳上登入");
    await page.getByLabel("訊息").press("Enter");
    // the cards are on the host's chat: the page to open, then the secret to fill
    let cards = 0;
    const reply = page.locator(".reply .text").last();
    for (
      let i = 0;
      i < 40 && !(await reply.filter({ hasText: "填好了" }).count());
      i += 1
    ) {
      const once = card(page).getByRole("button", { name: "這次允許" });
      if (await once.count()) {
        cards += 1;
        await once.click().catch(() => undefined);
      }
      await page.waitForTimeout(400);
    }
    await expect(reply).toContainText("填好了");
    // the fill card can only come from the host's gate (the hand has none)
    expect(cards).toBeGreaterThanOrEqual(1);
    const out = svc.seen.map((x) => x.toolOut).join("\n");
    expect(out).toContain("Hand site");
    expect(out).toContain("手腳站");
    expect(out).not.toContain(PW);
    // the hand never kept it
    expect(filesWith(handDir, PW)).toEqual([]);
    await svc.stop();
  } finally {
    await web.stop();
    await hand.kill();
    for (const m of (
      (await (await ctx.request.get("/api/machines")).json()) as {
        machines: { id: number; is_host: boolean }[];
      }
    ).machines.filter((x) => !x.is_host))
      await ctx.request.delete(`/api/machines/${m.id}`);
    await ctx.close();
  }
});
