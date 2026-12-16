import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, pick, SCREENS } from "./helpers";

/** Deleting from a Bot's work folder on the 檔案 page: one, then several at once. */

const WORK = path.resolve(import.meta.dirname, "../../target/e2e-delete-work");
let bot = 0;

test.afterEach(async ({ context }) => {
  if (bot) await context.request.delete(`/api/bots/${bot}`);
  bot = 0;
  rmSync(WORK, { recursive: true, force: true });
});

async function prepare(context: Parameters<typeof login>[0]) {
  rmSync(WORK, { recursive: true, force: true });
  mkdirSync(path.join(WORK, "old/nested"), { recursive: true });
  for (const f of ["a.txt", "b.txt", "c.txt", "keep.txt", "old/nested/x.txt"])
    writeFileSync(path.join(WORK, f), f);
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "刪檔Bot" },
  });
  bot = ((await r.json()) as { id: number }).id;
  const s = await context.request.put(`/api/settings/bot.work_dir?bot=${bot}`, {
    data: { value: WORK },
  });
  expect(s.ok()).toBeTruthy();
}

async function openWork(page: Page) {
  await page.goto("/#/outputs");
  await page.getByRole("radio", { name: "工作資料夾" }).check();
  // on a phone the selects fold behind 篩選
  const fold = page.getByRole("button", { name: "篩選" });
  if (await fold.isVisible()) await fold.click();
  await pick(page.getByRole("main"), "Bot", "刪檔Bot");
  await expect(page.getByRole("button", { name: /^a\.txt/ })).toBeVisible();
}

async function shots(page: Page, tag: string) {
  const box = page.getByRole("checkbox", { name: "選取 b.txt" });
  await box.check();
  await page.getByRole("checkbox", { name: "選取 old" }).check();
  await expect(page.getByText("已選 2 個")).toBeVisible();
  await page.screenshot({
    path: `${SCREENS}/workdir-delete-${tag}-select.png`,
  });
  await page.getByRole("toolbar").getByRole("button", { name: "刪除" }).click();
  const dlg = page.getByRole("dialog");
  await expect(dlg).toContainText("刪除 2 個項目？");
  await expect(dlg).toContainText("連同裡面的東西");
  // the dialog fades in
  await page.waitForTimeout(400);
  await page.screenshot({
    path: `${SCREENS}/workdir-delete-${tag}-confirm.png`,
  });
  return dlg;
}

test("delete one file, then select several (with a folder) and delete them", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await prepare(context);
  await openWork(page);

  await page.getByRole("button", { name: "刪除 a.txt" }).click();
  const one = page.getByRole("dialog");
  await expect(one).toContainText("刪除 a.txt？");
  await one.getByRole("button", { name: "取消" }).click();
  expect(existsSync(path.join(WORK, "a.txt"))).toBe(true);
  await page.getByRole("button", { name: "刪除 a.txt" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "刪除" }).click();
  await expect(page.getByRole("button", { name: /^a\.txt/ })).toHaveCount(0);
  expect(existsSync(path.join(WORK, "a.txt"))).toBe(false);

  const dlg = await shots(page, "desktop");
  await dlg.getByRole("button", { name: "刪除" }).click();
  await expect(page.getByRole("button", { name: /^old/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^b\.txt/ })).toHaveCount(0);
  expect(existsSync(path.join(WORK, "b.txt"))).toBe(false);
  expect(existsSync(path.join(WORK, "old"))).toBe(false);
  expect(existsSync(path.join(WORK, "c.txt"))).toBe(true);
  expect(existsSync(path.join(WORK, "keep.txt"))).toBe(true);
  await expect(page.getByRole("button", { name: /^keep\.txt/ })).toBeVisible();
});

test("the same on a phone: tick boxes and delete buttons are reachable", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await prepare(context);
  await openWork(page);
  const dlg = await shots(page, "phone");
  await dlg.getByRole("button", { name: "刪除" }).click();
  await expect(page.getByRole("button", { name: /^old/ })).toHaveCount(0);
  expect(existsSync(path.join(WORK, "old"))).toBe(false);
  expect(existsSync(path.join(WORK, "a.txt"))).toBe(true);
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(wide).toBe(false);
});
