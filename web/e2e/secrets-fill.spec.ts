import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** A saved login filled into a local test page: the card, the red warning, https-only cards. */

test.describe.configure({ mode: "serial" });

const PW = "Fill-e2e-pass-77";
const PAGE = `<!doctype html><html><head><meta charset="utf-8"><title>Sign in</title></head><body>
<form onsubmit="return false"><label>Email <input id="u" name="email" autocomplete="username"></label>
<label>Password <input id="p" type="password" name="pw" autocomplete="current-password"></label>
<label>Card number <input id="c" name="cardnumber" autocomplete="cc-number"></label></form></body></html>`;

/** A page on this machine, the only kind a browser test opens. */
async function site() {
  const server = createServer((_q, res) => {
    res.setHeader("Content-Type", "text/html");
    res.end(PAGE);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/login`,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

/** Allow every card once, until the reply is there. */
async function allowUntil(page: Page, text: string) {
  const reply = page.locator(".reply .text").last();
  for (let i = 0; i < 12; i += 1) {
    if (await reply.filter({ hasText: text }).count()) return;
    const once = card(page).getByRole("button", { name: "這次允許" });
    if (await once.count()) await once.click().catch(() => undefined);
    await page.waitForTimeout(400);
  }
  await expect(reply).toContainText(text);
}

/** What the tests of this file saved: removed after each, the server is shared. */
const made: number[] = [];

test.afterEach(async ({ context }) => {
  for (const id of made.splice(0))
    await context.request.delete(`/api/secrets/${id}`);
});

async function addSecret(
  context: Parameters<typeof login>[0],
  body: Record<string, unknown>,
) {
  const r = await context.request.post("/api/secrets", {
    data: { bots: [], hint: "", ...body },
  });
  expect(r.ok(), await r.text()).toBeTruthy();
  const id = ((await r.json()) as { secret: { id: number } }).secret.id;
  made.push(id);
  return id;
}

async function ask(page: Page, bot: number, text: string) {
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
}

const fill = (id: number, field = "password"): Move => ({
  call: [{ name: "browser", args: { action: "type", secret: id, field } }],
});

// FR-sec-13, FR-sec-14
test("a login on a listed site asks once, then always allow stops the asking", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const web = await site();
  await login(context);
  const id = await addSecret(context, {
    kind: "login",
    name: "本機站",
    fields: { sites: ["127.0.0.1"], username: "me", password: PW },
  });
  const svc = await loopService((_s, n): Move => {
    if (n === 0)
      return {
        call: [{ name: "browser", args: { action: "open", url: web.url } }],
      };
    if (n === 1) return fill(id);
    if (n === 2) return fill(id, "username");
    return { say: "填好了。" };
  });
  const bot = await loopBot(context, "填入甲", svc, {
    "bot.tools.browser": true,
    "bot.permission_mode": "rules",
  });
  await ask(page, bot, "登入");
  // open: allow; then the fill card
  const once = card(page).getByRole("button", { name: "這次允許" });
  await expect(once).toBeVisible();
  const always = card(page).getByRole("button", { name: "永遠允許這類" });
  for (let i = 0; i < 6 && !(await always.count()); i += 1) {
    await once.click();
    await page.waitForTimeout(600);
  }
  await expect(always).toBeVisible();
  await expect(card(page).getByRole("alert")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/secrets-fill-card.png` });
  await always.click();
  await card(page).getByRole("button", { name: "存成規則並允許" }).click();
  // the second fill (username) is covered by the rule: no more card
  await expect(page.locator(".reply .text").last()).toContainText("填好了", {
    timeout: 30000,
  });
  const out = svc.seen.map((x) => x.toolOut).join("\n");
  expect(out).not.toContain(PW);
  await svc.stop();
  await web.stop();
});

// FR-sec-15
test("a site the login does not list shows a red warning and no always allow", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const web = await site();
  await login(context);
  const id = await addSecret(context, {
    kind: "login",
    name: "別的站",
    fields: { sites: ["threads.net"], username: "me", password: PW },
  });
  const svc = await loopService((_s, n): Move => {
    if (n === 0)
      return {
        call: [{ name: "browser", args: { action: "open", url: web.url } }],
      };
    if (n === 1) return fill(id);
    return { say: "好了。" };
  });
  const bot = await loopBot(context, "填入乙", svc, {
    "bot.tools.browser": true,
    "bot.permission_mode": "rules",
  });
  await ask(page, bot, "登入");
  const warn = card(page).getByRole("alert");
  const once = card(page).getByRole("button", { name: "這次允許" });
  // the open card comes first; the fill card is the one that warns
  await expect(once).toBeVisible({ timeout: 30000 });
  if (!(await warn.count())) {
    await once.click();
    await expect(warn).toBeVisible({ timeout: 30000 });
  }
  await expect(warn).toContainText("可能是仿冒網站", { timeout: 30000 });
  await expect(
    card(page).getByRole("button", { name: "永遠允許這類" }),
  ).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/secrets-fill-phishing.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: `${SCREENS}/secrets-fill-phishing-m.png` });
  await card(page).getByRole("button", { name: "這次拒絕" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("好了");
  await svc.stop();
  await web.stop();
});

// FR-sec-16 (the http refusal itself is proven in crates/browser)
test("a card goes into a page on this machine, asked every time", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const web = await site();
  await login(context);
  const id = await addSecret(context, {
    kind: "card",
    name: "測試卡",
    fields: {
      number: "4242 4242 4242 4242",
      expiry: "12/29",
      cvv: "4096",
      holder: "A B",
    },
  });
  const svc = await loopService((_s, n): Move => {
    if (n === 0)
      return {
        call: [{ name: "browser", args: { action: "open", url: web.url } }],
      };
    if (n === 1) return fill(id, "number");
    return { say: "結束。" };
  });
  const bot = await loopBot(context, "填入丙", svc, {
    "bot.tools.browser": true,
    "bot.permission_mode": "rules",
  });
  await ask(page, bot, "付款");
  await allowUntil(page, "結束");
  expect(svc.seen[2]?.toolOut ?? "").not.toContain("4242424242424242");
  await svc.stop();
  await web.stop();
});
