import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { clearFlows, makeFlow } from "./flowsHelpers";
import { login, SCREENS } from "./helpers";

/** A workflow that watches a web page: its card, its settings, and the first look at a real page. */

const DIR = path.join(SCREENS, "watch");
const DESK = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };
const PAGE = "https://nodejs.org/en/about/previous-releases";

// leave no workflow behind for the specs after this one
test.afterEach(async ({ context }) => clearFlows(context));

test("a workflow watches a real page: picked, filled in, looked at", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const id = await makeFlow(context, "盯 Node 新版");
  await page.setViewportSize(DESK);
  await page.goto(`/#/automation/${id}`);
  await page.getByRole("button", { name: "新增節點" }).click();
  const palette = page.getByRole("dialog", { name: "新增節點" });
  await palette.getByRole("button", { name: "網頁有變化" }).click();
  const card = page.locator('[data-card="1"]');
  await expect(card).toContainText("還沒填網址");
  await page.screenshot({ path: `${DIR}/empty-1440.png` });

  // an address in this network is refused, with the reason
  const url = page.getByRole("textbox", { name: "要盯的網址" });
  await url.fill("http://127.0.0.1:1/");
  await url.press("Enter");
  const look = page.getByRole("button", { name: "現在看一次" });
  await look.click();
  await expect(page.locator(".fl-side .ui-field-error").first()).toBeVisible();
  await page.screenshot({ path: `${DIR}/refused-1440.png` });

  await url.fill(PAGE);
  await url.press("Enter");
  await page
    .getByRole("textbox", { name: "只看含這些字的地方（可以不填）" })
    .fill("LTS");
  await look.click();
  await expect(page.getByText(/^現在看到 \d+ 行$/)).toBeVisible({
    timeout: 30_000,
  });
  await expect(card).toContainText("nodejs.org/en/about");
  // the timer's own first look only remembers the page: nothing has run
  await expect(page.getByText(/^上次看：/)).toBeVisible({ timeout: 40_000 });
  await page.screenshot({ path: `${DIR}/looked-1440.png` });
  const runs = await context.request.get(`/api/flows/${id}/runs`);
  expect(((await runs.json()) as { runs: unknown[] }).runs).toEqual([]);

  await page.goto("/#/automation");
  await expect(page.getByText("盯 Node 新版").first()).toBeVisible();
  await page.screenshot({ path: `${DIR}/list-1440.png` });
  await page.setViewportSize(PHONE);
  await expect(page.locator(".ui-section").first()).toContainText("網頁有變化");
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(wide).toBeLessThanOrEqual(390);
  await page.screenshot({ path: `${DIR}/phone-390.png` });
});
