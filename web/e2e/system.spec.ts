import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** 管理 › 系統 laid out as FR-set-UX and ui-v6-system.png: 外觀, 通知, 備份 open; the rest folded. */

const SIZES = [
  ["1440", 1440, 900],
  ["390", 390, 844],
] as const;

async function updateWaiting(page: Page) {
  // a new version waits, so the folded group carries the dot
  await page.route("**/api/system/update", async (route) => {
    const r = await route.fetch();
    const body = await r.json();
    await route.fulfill({ response: r, json: { ...body, available: true } });
  });
}

/** Scroll `top` to the top of the page column, then shoot; again a screen further down while there is more. */
async function shoot(page: Page, name: string, top: string, screens = 1) {
  await page.getByRole("button", { name: top }).evaluate((el) => {
    el.scrollIntoView({ block: "start" });
  });
  await page.screenshot({ path: `${SCREENS}/system-${name}.png` });
  for (let i = 2; i <= screens; i++) {
    await page.locator(".pg").evaluate((el) => {
      el.scrollBy(0, el.clientHeight - 80);
    });
    await page.screenshot({ path: `${SCREENS}/system-${name}-${i}.png` });
  }
}

for (const [label, width, height] of SIZES) {
  // FR-set-UX, FR-set-26
  test(`system page groups at ${label}`, async ({ page, context }) => {
    await login(context);
    await page.setViewportSize({ width, height });
    await updateWaiting(page);
    await page.goto("/#/manage/system");
    const titles = page.locator("main h2");
    await expect(titles).toHaveText(["外觀", "通知", "備份"]);
    const more = page.getByRole("button", { name: /連線、更新、診斷/ });
    await expect(more.getByRole("img", { name: "有新版本" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/system-default-${label}.png` });

    await more.click();
    await expect(page.getByRole("switch", { name: "https" })).toBeVisible();
    await expect(page.getByTestId("update-card")).toBeVisible();
    await expect(page.getByRole("heading", { name: "診斷" })).toBeVisible();
    await shoot(page, `more-${label}`, "連線、更新、診斷", 4);
    await more.click();

    const machine = page.getByRole("button", { name: "這台電腦和資料" });
    await machine.click();
    await expect(page.getByTestId("needs-card")).toBeVisible();
    await expect(page.getByTestId("sandbox-card")).toBeVisible();
    await expect(page.getByTestId("storage-card")).toBeVisible();
    await shoot(page, `machine-${label}`, "這台電腦和資料", 3);
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
  });
}
