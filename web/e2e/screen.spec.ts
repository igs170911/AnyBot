import { expect, type Locator, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import {
  freshDir,
  type Hand,
  joinHand,
  startServer,
  type TestServer,
} from "./machineHelpers";

/**
 * The screen tool's state on 管理 › 機器 (FR-scr-24): the host and a real
 * second `anybot` check by themselves (when the program starts, when the hand
 * connects) and say 「螢幕操作還沒準備好」 with the reason; 「重試螢幕操作」 asks
 * again (the other computer too). The end-to-end build pins no driver on
 * purpose (`screen_here.rs`: it never downloads one), so the reason is always
 * that there is none. The cover for card numbers is a switch on the same page
 * (FR-scr-4).
 */
test.describe.configure({ mode: "serial" });

let server: TestServer;
let hand: Hand | null = null;

test.beforeAll(async () => {
  server = await startServer(freshDir("e2e-screen-host"));
});

test.afterAll(async () => {
  await hand?.kill();
  await server.stop();
});

const shot = (page: import("@playwright/test").Page, name: string) =>
  page.screenshot({ path: `${SCREENS}/${name}.png` });

// FR-scr-4, FR-scr-24
test("the_screen_tool_says_why_it_is_not_ready_and_retry_asks_again", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  hand = await joinHand(ctx, server.url, freshDir("e2e-screen-hand"));
  const list = (await (await ctx.request.get("/api/machines")).json()) as {
    machines: { id: number; caps: { screen: boolean } | null }[];
  };
  test.skip(
    !list.machines[0]?.caps?.screen,
    "this computer shows no desktop, so there is no screen tool to check",
  );
  const page = await ctx.newPage();
  await page.goto("/#/manage/machines");
  const rows = page.locator(".ui-list-row");
  const host = rows.nth(0);
  // nobody pressed anything: both computers checked on their own and say why
  const noDriver = /螢幕操作還沒準備好：這個版本還沒有可用的底層/;
  await expect(page.getByText(noDriver)).toHaveCount(2);
  await shot(page, "screen-machines-no-driver");

  // 重試螢幕操作 in a row's menu asks that computer again and shows its answer
  const retry = async (row: Locator, id: number, menuShot?: string) => {
    await row.getByRole("button", { name: "更多" }).click();
    const item = page.getByRole("menuitem", { name: "重試螢幕操作" });
    await expect(item).toBeVisible();
    if (menuShot) await shot(page, menuShot);
    const answer = page.waitForResponse(
      (r) => new URL(r.url()).pathname === `/api/machines/${id}/screen/retry`,
    );
    await item.click();
    const res = await answer;
    expect(res.status()).toBe(200);
    expect((await res.json()).caps.screen_state).toMatchObject({
      ready: false,
      code: "no_driver",
    });
    await expect(page.getByText(noDriver)).toHaveCount(2);
  };
  const [hostId, handId] = list.machines.map((m) => m.id) as [number, number];
  await retry(host, hostId, "screen-machines-menu");
  // the other computer: asked over the line, it answers with its own state
  await retry(rows.nth(1), handId);

  // the cover for card numbers and codes: on, and a switch
  const card = page.locator(".ui-section", { hasText: "螢幕操作" }).last();
  const sw = card.getByRole("switch", { name: "遮住卡號和驗證碼" });
  await expect(sw).toBeChecked();
  await sw.click();
  await expect(sw).not.toBeChecked();
  expect(
    (
      await (
        await ctx.request.get("/api/settings/screen.mask_sensitive")
      ).json()
    ).value,
  ).toBe(false);
  await sw.click();
  await shot(page, "screen-machines-card");
  await ctx.close();
});
