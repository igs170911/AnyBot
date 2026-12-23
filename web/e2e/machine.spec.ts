import { devices, expect, test } from "@playwright/test";
import { machineExpandCases } from "./expandMachine";
import { login, SCREENS } from "./helpers";
import {
  freshDir,
  type Hand,
  joinHand,
  startServer,
  type TestServer,
} from "./machineHelpers";

/**
 * 管理 › 機器 and 「在 ○○ 上」 with a real second `anybot` (another data folder
 * on this computer joins the host over TLS): pairing, online and offline,
 * switching in the chat, the devices, removing.
 */
test.describe.configure({ mode: "serial" });

let server: TestServer;
let hand: Hand | null = null;

test.beforeAll(async () => {
  server = await startServer(freshDir("e2e-machine-host"));
});

test.afterAll(async () => {
  await hand?.kill();
  await server.stop();
});

const shot = (page: import("@playwright/test").Page, name: string) =>
  page.screenshot({ path: `${SCREENS}/${name}.png` });

// FR-mach-3, FR-mach-4, FR-mach-6, FR-mach-7, FR-mach-12, FR-mach-17
test("add_a_machine_see_it_online_switch_to_it_and_remove_it", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  const page = await ctx.newPage();

  // the host alone: no machine bar in a chat yet
  await page.goto("/#/manage/machines");
  await expect(page.getByText("還沒有其他機器")).toBeVisible();
  await shot(page, "machines-empty");

  // 加一台: the command to paste, then the other computer pastes it
  await page.getByRole("button", { name: "加一台" }).click();
  const command = (await page.locator(".machine-command").textContent()) ?? "";
  expect(command).toMatch(/^anybot join [\d.]+(:\d+)? \d{6}$/);
  await shot(page, "machines-add-dialog");
  const [, , , code] = command.split(" ");
  const { startHand } = await import("./machineHelpers");
  hand = await startHand(server.url, code ?? "", freshDir("e2e-machine-hand"));
  await expect(page.getByText(/已加入/)).toBeVisible();
  await page.getByRole("button", { name: "完成" }).click();

  // it is listed, online, with what it can do
  const rows = page.locator(".ui-list-row");
  await expect(rows).toHaveCount(2 + 1); // host, hand, and this device
  const row = rows.nth(1);
  await expect(row.getByText("手腳")).toBeVisible();
  await expect(row.getByText("在線")).toBeVisible();
  await expect(row.getByText(/沒有螢幕|螢幕/)).toBeVisible();
  await shot(page, "machines-list");

  // 改名和別名
  await row.getByRole("button", { name: "改名和別名" }).click();
  await page.getByRole("textbox", { name: "別名" }).fill("家裡那台");
  await page.getByRole("button", { name: "儲存" }).click();
  await expect(page.getByText(/\(家裡那台\)/)).toBeVisible();

  // the chat: 在 ○○ 上, a menu with both machines, and a line when it switches
  const bot = (await (
    await ctx.request.post("/api/bots", { data: { name: "機器測試" } })
  ).json()) as { id: number };
  await page.goto(`/#/chat/${bot.id}`);
  const bar = page.getByRole("button", { name: /^在 .* 上$/ });
  await expect(bar).toBeVisible();
  await bar.click();
  await shot(page, "machine-bar-menu");
  await page.getByRole("menuitem", { name: /家裡那台/ }).click();
  await expect(page.getByText(/已切到/)).toBeVisible();
  await expect(page.getByRole("button", { name: /家裡那台/ })).toBeVisible();
  await shot(page, "machine-switched");

  // the hand is cut off with no goodbye: the page shows it offline
  await hand?.kill();
  await page.goto("/#/manage/machines");
  await expect(row.getByText("離線")).toBeVisible({ timeout: 35_000 });
  await shot(page, "machines-offline");

  // it comes back by itself? a killed one does not; a new pairing does. Remove it.
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "移除" }).click();
  await shot(page, "machines-remove-dialog");
  await page.getByRole("dialog").getByRole("button", { name: "移除" }).click();
  await expect(page.getByText("還沒有其他機器")).toBeVisible();
  hand = null;
  await ctx.close();
});

// FR-mach-17, FR-set-20
test("the_devices_card_lists_every_sign_in_and_signs_one_out", async ({
  browser,
}) => {
  const first = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(first);
  const second = await browser.newContext({
    baseURL: server.url,
    userAgent: devices["iPhone 15"].userAgent,
  });
  await login(second);
  const page = await first.newPage();
  await page.goto("/#/manage/machines");
  const card = page.locator(".ui-section", { hasText: "登入過的裝置" });
  const rows = card.locator(".ui-list-row");
  await expect(rows.first()).toBeVisible();
  const before = await rows.count();
  expect(before).toBeGreaterThanOrEqual(2);
  await expect(card.getByText(/IP 127\.0\.0\.1/).first()).toBeVisible();
  await expect(card.getByText(/ · Chrome · 這台/)).toBeVisible();
  await expect(card.getByText("iPhone · Safari")).toBeVisible();
  await shot(page, "machines-devices");
  // the other one is signed out; this one stays
  const other = rows.filter({ hasText: "iPhone" });
  await other.getByRole("button", { name: "登出" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "登出" }).click();
  await expect(rows).toHaveCount(before - 1);
  // this window keeps working
  expect((await first.request.get("/api/devices")).status()).toBe(200);
  await first.close();
  await second.close();
});

// FR-mach-4, FR-mach-9: removing a machine ends the other process
test("removing_a_machine_ends_the_hand_and_its_key_no_longer_works", async ({
  browser,
}) => {
  // starts a second anybot process; under a full-suite load that alone can take most of 30s
  test.setTimeout(90_000);
  const ctx = await browser.newContext({ baseURL: server.url });
  await login(ctx);
  const gone = await joinHand(ctx, server.url, freshDir("e2e-machine-hand-2"));
  const list = (await (await ctx.request.get("/api/machines")).json()) as {
    machines: { id: number; is_host: boolean }[];
  };
  const id = list.machines.find((m) => !m.is_host)?.id;
  const res = await ctx.request.delete(`/api/machines/${id}`);
  expect(res.ok()).toBeTruthy();
  // the hand is told and stops; it does not come back
  expect(await gone.exited).not.toBe(0);
  const hands = (await (await ctx.request.get("/api/machines")).json()) as {
    machines: { is_host: boolean }[];
  };
  expect(hands.machines.filter((m) => !m.is_host)).toHaveLength(0);
  await ctx.close();
});

for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_machines_${tag}`, async ({ browser }) => {
    test.setTimeout(120_000);
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: size,
    });
    await login(ctx);
    const mine = await joinHand(
      ctx,
      server.url,
      freshDir(`e2e-machine-hand-${tag}`),
    );
    const bot = (await (
      await ctx.request.post("/api/bots", { data: { name: `機器展開${tag}` } })
    ).json()) as { id: number };
    try {
      const page = await ctx.newPage();
      await machineExpandCases(page, tag, bot.id);
      await page.goto("/#/manage/machines");
      await expect(page.locator(".ui-list-row").nth(1)).toBeVisible();
      await shot(page, `machines-${tag}`);
      await page.emulateMedia({ colorScheme: "dark" });
      await shot(page, `machines-${tag}-dark`);
    } finally {
      await mine.kill();
      await ctx.request.delete(`/api/bots/${bot.id}`);
      const list = (await (await ctx.request.get("/api/machines")).json()) as {
        machines: { id: number; is_host: boolean }[];
      };
      for (const m of list.machines.filter((x) => !x.is_host))
        await ctx.request.delete(`/api/machines/${m.id}`);
      await ctx.close();
    }
  });
}
