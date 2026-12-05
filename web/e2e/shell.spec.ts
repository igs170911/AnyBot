import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

test("shell_fits_360px", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 360, height: 640 });
  for (const hash of ["#/", "#/memory", "#/manage/system", "#/manage/bot"]) {
    await page.goto(`/${hash}`);
    await expect(page.locator("main")).toBeVisible();
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(overflow, hash).toBeLessThanOrEqual(0);
  }
  await page.goto("/#/");
  await expect(
    page.getByRole("navigation", { name: "側邊欄" }),
  ).not.toBeInViewport();
  // a phone's home is the Bot list with its tab bar, not the rail
  await expect(page.getByRole("heading", { name: "AnyBot" })).toBeVisible();
  await expect(page.getByRole("navigation", { name: "主選單" })).toBeVisible();
});

// FR-set-9
test("theme_change_persists_per_device", async ({ page, browser, context }) => {
  await login(context);
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/#/manage/system");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.getByText("深色", { exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");

  const other = await browser.newContext({
    baseURL: test.info().project.use.baseURL,
  });
  await login(other);
  const second = await other.newPage();
  await second.emulateMedia({ colorScheme: "light" });
  await second.goto("/#/manage/system");
  await expect(second.getByText("跟系統", { exact: true })).toBeVisible();
  await expect(second.locator("html")).toHaveAttribute("data-theme", "light");
  await other.close();

  await page.getByText("跟系統", { exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});

test("save_screenshots", async ({ browser, context }) => {
  await login(context);
  const shots: [string, number, number, string][] = [
    ["shell-desktop", 1440, 900, "#/"],
    ["shell-mobile", 390, 844, "#/"],
    ["manage-system", 1440, 900, "#/manage/system"],
  ];
  for (const [name, width, height, hash] of shots) {
    const ctx = await browser.newContext({
      baseURL: test.info().project.use.baseURL,
      viewport: { width, height },
      storageState: await context.storageState(),
    });
    const p = await ctx.newPage();
    await p.goto(`/${hash}`);
    await expect(p.locator("main")).toBeVisible();
    await p.screenshot({ path: `${SCREENS}/${name}.png` });
    await ctx.close();
  }
});

test("resizing from desktop to phone width closes the sidebar drawer", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  const bots = (await (await context.request.get("/api/bots")).json()).bots;
  await page.goto(`/#/chat/${bots[0].id}`);
  await expect(page.locator("nav.rail")).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(400);
  await expect(page.locator("nav.rail.open")).toHaveCount(0);
  const box = await page.locator("nav.rail").boundingBox();
  expect(box === null || box.x + box.width <= 1).toBe(true);
  await page.screenshot({
    path: "../target/uifix-shots/shell-resized-390.png",
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(page.locator("nav.rail")).toBeVisible();
  const back = await page.locator("nav.rail").boundingBox();
  expect(back && back.x >= 0).toBe(true);
});
