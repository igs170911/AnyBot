import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

const advanced = (page: Page) => page.getByRole("button", { name: /進階/ });

// FR-set-11
test("design_sheet_and_font_slices", async ({ page, context }) => {
  await login(context);
  const fonts: string[] = [];
  page.on("request", (r) => {
    if (r.url().includes("/fonts/gensen/") && r.url().endsWith(".woff2"))
      fonts.push(r.url());
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/design");
  await expect(page.getByText("AnyBot 設計規範（樣張）")).toBeVisible();
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: `${SCREENS}/ds-sheet.png` });
  const family = await page.evaluate(
    () => getComputedStyle(document.body).fontFamily,
  );
  expect(family).toContain("GenSenRounded2 TW");
  expect(
    await page.evaluate(() =>
      document.fonts.check('700 22px "GenSenRounded2 TW"', "設計"),
    ),
  ).toBe(true);
  await page.screenshot({
    path: `${SCREENS}/ds-font-zoom.png`,
    clip: { x: 40, y: 40, width: 480, height: 80 },
  });
  // only the slices this page needs, not all 48 (14 here: a handful per weight)
  expect(fonts.length).toBeGreaterThan(0);
  expect(fonts.length).toBeLessThanOrEqual(20);
  // the worker's precache list holds the shell only, never a font slice
  const sw = await (await page.request.get("/sw.js")).text();
  expect(sw).not.toContain("woff2");
  expect(sw).toContain('startsWith("/fonts/")');
});

// FR-set-5
test("settings_save_shows_saved_and_error_toast_with_retry", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/bot/default");
  await advanced(page).click();
  const threads = page.getByLabel("同時對話數", { exact: true });
  await threads.fill("4");
  await threads.blur();
  const toast = page.getByRole("status");
  await expect(toast).toContainText("已儲存");
  await page.screenshot({ path: `${SCREENS}/ds-manage-bot.png` });
  await page.screenshot({ path: `${SCREENS}/ds-toast-saved.png` });

  // a failed save says why and offers a retry that saves it
  let fail = true;
  await page.route("**/api/settings/**", async (route) => {
    if (fail && route.request().method() === "PUT")
      await route.fulfill({
        status: 500,
        contentType: "application/json",
        body: JSON.stringify({ error: "連不到主機" }),
      });
    else await route.continue();
  });
  await threads.fill("6");
  await threads.blur();
  await expect(toast).toContainText("沒存上");
  await page.screenshot({ path: `${SCREENS}/ds-toast-error.png` });
  fail = false;
  await toast.getByRole("button", { name: "重試" }).click();
  await expect(toast).toContainText("已儲存");
  await page.reload();
  await advanced(page).click();
  await expect(page.getByLabel("同時對話數", { exact: true })).toHaveValue("6");
});
