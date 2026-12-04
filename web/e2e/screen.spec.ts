import { expect, test } from "@playwright/test";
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
 * second `anybot` say 「螢幕操作還沒準備好」 with the reason, and 「重試螢幕操作」
 * asks again (the other computer too). This build pins no driver yet, so
 * after a retry the reason is that there is none. The cover for card numbers
 * is a switch on the same page (FR-scr-4).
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
    machines: { caps: { screen: boolean } | null }[];
  };
  test.skip(
    !list.machines[0]?.caps?.screen,
    "this computer shows no desktop, so there is no screen tool to check",
  );
  const page = await ctx.newPage();
  await page.goto("/#/manage/machines");
  const rows = page.locator(".ui-list-row");
  const host = rows.nth(0);
  await expect(
    page.getByText(/螢幕操作還沒準備好：還沒檢查過/).first(),
  ).toBeVisible();
  await shot(page, "screen-machines-not-checked");

  // the host: 重試螢幕操作 from the menu
  await host.getByRole("button", { name: "更多" }).click();
  await shot(page, "screen-machines-menu");
  await page.getByRole("menuitem", { name: "重試螢幕操作" }).click();
  await expect(
    page.getByText(/螢幕操作還沒準備好：這個版本還沒有可用的底層/).first(),
  ).toBeVisible();
  await shot(page, "screen-machines-no-driver");

  // the other computer: asked over the line, it answers with its own state
  const other = rows.nth(1);
  await expect(page.getByText(/螢幕操作還沒準備好/).last()).toBeVisible();
  await other.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "重試螢幕操作" }).click();
  await expect(
    page.getByText(/螢幕操作還沒準備好：這個版本還沒有可用的底層/),
  ).toHaveCount(2);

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
