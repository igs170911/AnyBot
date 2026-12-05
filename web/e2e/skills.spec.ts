import { type Browser, expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { skillMd, zipOf } from "./skillsHelpers";

const upload = async (page: Page, files: Record<string, string>) => {
  await page.goto("/#/manage/skills/add");
  await page
    .locator('input[type="file"]')
    .first()
    .setInputFiles({
      name: "skill.zip",
      mimeType: "application/zip",
      buffer: zipOf(files),
    });
};

const names = async (page: Page) =>
  (
    (await (await page.request.get("/api/skills")).json()) as {
      skills: { name: string; version: number; id: number }[];
    }
  ).skills;

// skills this file installs are removed again: the list is shared by later specs
let before: number[] = [];
let rulesBefore: number[] = [];
const listed = async (browser: Browser) => {
  const context = await browser.newContext();
  await login(context);
  const res = await context.request.get("/api/skills");
  const { skills } = (await res.json()) as { skills: { id: number }[] };
  // trusting a skill's scripts for every Bot adds rules to the template (bot 0)
  const r = await context.request.get("/api/gate/rules?bot=0");
  const { rules } = (await r.json()) as { rules: { id: number }[] };
  return {
    context,
    ids: skills.map((s) => s.id),
    rules: rules.map((x) => x.id),
  };
};
test.beforeAll(async ({ browser }) => {
  const { context, ids, rules } = await listed(browser);
  before = ids;
  rulesBefore = rules;
  await context.close();
});
test.afterAll(async ({ browser }) => {
  const { context, ids, rules } = await listed(browser);
  for (const id of ids.filter((i) => !before.includes(i)))
    await context.request.delete(`/api/skills/${id}`);
  for (const id of rules.filter((i) => !rulesBefore.includes(i)))
    await context.request.delete(`/api/gate/rules/${id}`);
  await context.close();
});

// FR-skill-21
test("skills_list_has_the_builtin_ones_and_searches", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/skills");
  await expect(page.getByRole("heading", { name: "技能" })).toBeVisible();
  const pdf = page.locator(".ui-list-row", { hasText: "pdf" }).first();
  await expect(pdf).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-list.png` });
  await page.getByLabel("搜尋技能").fill("xlsx");
  await expect(page.locator(".ui-list-row")).toHaveCount(1);
  await page.getByLabel("搜尋技能").fill("沒有這個");
  await expect(page.getByText("沒有符合的技能")).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByLabel("搜尋技能").fill("");
  await page.screenshot({ path: `${SCREENS}/skills-list-phone.png` });
});

// FR-skill-6, NFR-skill-5, FR-skill-5
test("an_uploaded_zip_waits_on_a_card_and_only_install_keeps_it", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await upload(page, {
    "SKILL.md": skillMd("e2e-sheet", "做表格", "第一版"),
    "scripts/run.py": "print('hi')",
  });
  const card = page.getByRole("dialog", { name: "e2e-sheet" });
  await expect(card).toBeVisible();
  await expect(card).toContainText("做表格");
  expect((await names(page)).some((s) => s.name === "e2e-sheet")).toBe(false);
  await card.getByRole("button", { name: /檔案（2）/ }).click();
  await card.getByRole("button", { name: /scripts\/run\.py/ }).click();
  await expect(card.getByText("print('hi')")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-card.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: `${SCREENS}/skills-card-phone.png` });
  await page.setViewportSize({ width: 1440, height: 900 });
  await card.getByRole("button", { name: "安裝" }).click();
  await expect(page).toHaveURL(/#\/manage\/skills\/\d+$/);
  await expect(page.getByRole("heading", { name: "e2e-sheet" })).toBeVisible();
  expect((await names(page)).some((s) => s.name === "e2e-sheet")).toBe(true);

  // closing the card instead keeps nothing
  await upload(page, { "SKILL.md": skillMd("e2e-nope", "不要", "x") });
  const nope = page.getByRole("dialog", { name: "e2e-nope" });
  await expect(nope).toBeVisible();
  await nope.getByRole("button", { name: "取消" }).click();
  await expect(nope).toHaveCount(0);
  expect((await names(page)).some((s) => s.name === "e2e-nope")).toBe(false);
});

// NFR-skill-4
test("a_zip_with_a_path_outside_is_refused_with_the_reason", async ({
  page,
  context,
}) => {
  await login(context);
  await upload(page, {
    "SKILL.md": skillMd("e2e-bad", "壞的", "x"),
    "../x": "no",
  });
  await expect(page.getByText(/\.\.\/x/)).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

// FR-skill-4, FR-skill-22, FR-skill-6
test("same_name_shows_the_diff_edit_makes_versions_and_restore_goes_back", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await upload(page, { "SKILL.md": skillMd("e2e-ver", "版本", "第一版") });
  await page.getByRole("dialog").getByRole("button", { name: "安裝" }).click();
  await expect(page.getByRole("heading", { name: "e2e-ver" })).toBeVisible();
  // turn it off: an update must not turn it back on
  await page
    .getByRole("switch", { name: "e2e-ver關閉" })
    .or(page.getByRole("switch", { name: "e2e-ver開啟" }))
    .first()
    .click();

  await upload(page, { "SKILL.md": skillMd("e2e-ver", "版本", "第二版") });
  const card = page.getByRole("dialog", { name: "e2e-ver" });
  await expect(card).toContainText("第 1 版到第 2 版");
  await expect(card.getByText("+ 第二版")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-card-update.png` });
  await card.getByRole("button", { name: "更新" }).click();
  await expect(page.getByRole("heading", { name: "e2e-ver" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "e2e-ver關閉" })).toBeVisible();

  // edit SKILL.md in place: a third version
  const area = page.getByLabel("SKILL.md 內容");
  await expect(area).toHaveValue(/第二版/);
  await area.fill(skillMd("e2e-ver", "版本", "第三版"));
  await page.getByRole("button", { name: "存新版" }).click();
  await expect(page.getByText("第 3 版").first()).toBeVisible();
  await page.screenshot({
    path: `${SCREENS}/skills-detail.png`,
    fullPage: true,
  });

  // look at what the first version differs by, then go back to it
  await page.getByRole("button", { name: "看差異" }).last().click();
  const diff = page.getByRole("dialog");
  await expect(diff.getByText("+ 第三版")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-diff.png` });
  await diff.getByRole("button", { name: "還原到第 1 版" }).click();
  await expect(area).toHaveValue(/第一版/);
  const row = (await names(page)).find((s) => s.name === "e2e-ver");
  expect(row?.version).toBe(4);
  // the switch kept its state
  await expect(page.getByRole("switch", { name: "e2e-ver關閉" })).toBeVisible();
});

// FR-skill-16
test("trust_the_scripts_once_for_every_bot", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await upload(page, {
    "SKILL.md": skillMd("e2e-trust", "腳本", "x"),
    "scripts/run.py": "print(1)",
  });
  await page.getByRole("dialog").getByRole("button", { name: "安裝" }).click();
  await expect(page.getByText("0 ")).toHaveCount(0);
  await page.getByRole("button", { name: "信任腳本" }).click();
  await expect(page.getByText("已信任 1／1 個")).toBeVisible();
  await page.screenshot({
    path: `${SCREENS}/skills-trust.png`,
    fullPage: true,
  });
});

// FR-skill-21
test("export_download_delete_and_recently_deleted", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await upload(page, { "SKILL.md": skillMd("e2e-gone", "刪", "x") });
  await page.getByRole("dialog").getByRole("button", { name: "安裝" }).click();
  await expect(page.getByRole("heading", { name: "e2e-gone" })).toBeVisible();

  const more = page.locator(".pg-head").getByRole("button", { name: "更多" });
  await more.click();
  await page.screenshot({ path: `${SCREENS}/skills-menu.png` });
  const download = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "匯出 zip" }).click();
  expect((await download).suggestedFilename()).toBe("e2e-gone.zip");

  await more.click();
  await page.getByRole("menuitem", { name: "刪除" }).click();
  const ask = page.getByRole("dialog", { name: "刪除" });
  await page.screenshot({ path: `${SCREENS}/skills-delete.png` });
  await ask.getByRole("button", { name: "刪除" }).click();
  await expect(page).toHaveURL(/#\/manage\/skills$/);
  await expect(page.getByText("最近刪除")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-deleted.png` });
  await page.getByRole("button", { name: "復原" }).first().click();
  // back in the list, and gone from 最近刪除 (for a moment both lists may show it)
  const rows = page.locator(".ui-list-row", { hasText: "e2e-gone" });
  const deleted = rows.filter({ hasText: "30 天內可以復原" });
  await expect(deleted).toHaveCount(0);
  await expect(rows).toBeVisible();
  expect((await names(page)).some((s) => s.name === "e2e-gone")).toBe(true);
});

// FR-skill-8
test("the_market_adds_a_builtin_pack_through_the_card", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/skills/add");
  await expect(page.getByText("內建技能包")).toBeVisible();
  await expect(page.getByText("Anthropic 開源技能")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/skills-add.png`, fullPage: true });
  await page.getByRole("button", { name: "加入", exact: true }).first().click();
  const card = page.getByRole("dialog");
  await expect(card).toBeVisible();
  const before = (await names(page)).length;
  await card.getByRole("button", { name: "安裝" }).click();
  await expect(page).toHaveURL(/#\/manage\/skills\/\d+$/);
  expect((await names(page)).length).toBe(before + 1);
});
