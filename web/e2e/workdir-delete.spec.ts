import {
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, pick, SCREENS } from "./helpers";

/** Managing a Bot's work folder on the 檔案 page: mkdir, upload, rename, search, delete. */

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

async function clickRowDelete(page: Page, name: string) {
  const row = page
    .locator(".wd-list li")
    .filter({
      has: page.getByRole("button", {
        name: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`),
      }),
    })
    .first();
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "刪除" }).click();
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

test("create folder, upload file, rename, search, and delete one or several", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await prepare(context);
  await openWork(page);

  // create a new folder
  await page.getByRole("button", { name: "新增資料夾" }).click();
  const mkDlg = page.getByRole("dialog");
  await mkDlg.getByRole("textbox", { name: "名稱" }).fill("assets");
  await mkDlg.getByRole("button", { name: "確定" }).click();
  await expect(page.getByRole("button", { name: /^assets/ })).toBeVisible();
  expect(existsSync(path.join(WORK, "assets"))).toBe(true);

  // upload a file directly into the folder
  await page.getByTestId("wd-upload-input").setInputFiles({
    name: "uploaded.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("uploaded-bytes"),
  });
  await expect(
    page.getByRole("button", { name: /^uploaded\.txt/ }),
  ).toBeVisible();
  expect(readFileSync(path.join(WORK, "uploaded.txt"), "utf8")).toBe(
    "uploaded-bytes",
  );

  // rename uploaded.txt -> renamed.txt via the row menu
  const upRow = page
    .locator(".wd-list li")
    .filter({ has: page.getByRole("button", { name: /^uploaded\.txt/ }) })
    .first();
  await upRow.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "重新命名" }).click();
  const renDlg = page.getByRole("dialog");
  await renDlg.getByRole("textbox", { name: "名稱" }).fill("renamed.txt");
  await renDlg.getByRole("button", { name: "確定" }).click();
  await expect(
    page.getByRole("button", { name: /^renamed\.txt/ }),
  ).toBeVisible();
  expect(existsSync(path.join(WORK, "renamed.txt"))).toBe(true);
  await page.screenshot({ path: `${SCREENS}/workdir-manage-desktop.png` });

  // search filters the current folder
  const search = page.getByRole("searchbox", {
    name: "搜尋這一層的檔案或資料夾",
  });
  await search.fill("renamed");
  await expect(page.locator(".wd-list li")).toHaveCount(1);
  await search.fill("");
  await expect(page.getByRole("button", { name: /^a\.txt/ })).toBeVisible();

  // delete one file via the row menu
  await clickRowDelete(page, "a.txt");
  const one = page.getByRole("dialog");
  await expect(one).toContainText("刪除 a.txt？");
  await one.getByRole("button", { name: "取消" }).click();
  expect(existsSync(path.join(WORK, "a.txt"))).toBe(true);
  await clickRowDelete(page, "a.txt");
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

test("the same on a phone: tick boxes, tools and delete buttons are reachable", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await prepare(context);
  await openWork(page);
  await page.screenshot({ path: `${SCREENS}/workdir-manage-phone.png` });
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

for (const [tag, width, height] of [
  ["desktop", 1440, 900],
  ["phone", 390, 844],
] as const) {
  test(`many items and a very long name keep the list and the question inside the window (${tag})`, async ({
    page,
    context,
  }) => {
    await page.setViewportSize({ width, height });
    await prepare(context);
    // a file name may be 255 bytes at most: 90 of Chinese and 120 letters with no space
    const long = `0-${"很長的檔名".repeat(6)}${"x".repeat(120)}.txt`;
    writeFileSync(path.join(WORK, long), "long");
    for (let i = 0; i < 12; i++)
      writeFileSync(path.join(WORK, `many-${i}.txt`), "m");
    await openWork(page);
    const fits = async () => {
      const dlg = page.getByRole("dialog");
      await page.waitForTimeout(400);
      const box = await dlg.boundingBox();
      expect(box).not.toBeNull();
      if (box) {
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.x + box.width).toBeLessThanOrEqual(width);
        expect(box.y + box.height).toBeLessThanOrEqual(height);
      }
      // nothing inside the question sticks out of it
      expect(await dlg.evaluate((d) => d.scrollWidth > d.clientWidth)).toBe(
        false,
      );
      return dlg;
    };
    // the long name alone: it is in the title of the question
    await clickRowDelete(page, long);
    const one = await fits();
    await page.screenshot({
      path: `${SCREENS}/workdir-delete-${tag}-long-confirm.png`,
    });
    await one.getByRole("button", { name: "取消" }).click();
    await page.getByRole("button", { name: "全選這一層" }).click();
    await expect(page.getByText("已選 18 個")).toBeVisible();
    const inside = () =>
      page.evaluate(
        () => document.documentElement.scrollWidth <= window.innerWidth,
      );
    expect(await inside()).toBe(true);
    await page.screenshot({
      path: `${SCREENS}/workdir-delete-${tag}-many-select.png`,
    });
    await page
      .getByRole("toolbar")
      .getByRole("button", { name: "刪除" })
      .click();
    const dlg = await fits();
    await expect(dlg).toContainText("刪除 18 個項目？");
    await expect(dlg).toContainText("還有 13 個");
    expect(await inside()).toBe(true);
    await page.screenshot({
      path: `${SCREENS}/workdir-delete-${tag}-many-confirm.png`,
    });
    await dlg.getByRole("button", { name: "取消" }).click();
  });
}
