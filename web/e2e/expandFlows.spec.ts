import { expect, type Page, test } from "@playwright/test";
import { expand } from "./expandHelpers";
import { clearFlows, firstBot, makeFlow, morningGraph } from "./flowsHelpers";
import { login, SCREENS } from "./helpers";

/** 全部展開 for the workflow canvas (its own file: expand.spec.ts is at the file-length limit). The canvas is desktop only (FR-wf-2). */

/** A drawer sits flush on the right edge (ui/Drawer), so it is not measured like a popover; it is pictured. */
async function drawerShot(page: Page, name: string) {
  await expect(page.locator(".ui-drawer")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/expand-${name}.png` });
}

test.afterEach(async ({ context }) => clearFlows(context));

test("expand_flows_desktop", async ({ page, context }) => {
  await login(context);
  const id = await makeFlow(
    context,
    "Threads 晨報",
    morningGraph(await firstBot(context)),
  );
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/automation/${id}`);
  const name = page.getByRole("button", { name: "工作流選單" });
  await name.click();
  await expand(page, "desktop-flow-menu", page.getByRole("menu"), name);
  await page.keyboard.press("Escape");
  const add = page.getByRole("button", { name: "新增節點" });
  await add.click();
  await expand(
    page,
    "desktop-flow-palette",
    page.getByRole("dialog", { name: "新增節點" }),
    add,
  );
  await page.keyboard.press("Escape");
  const search = page
    .getByRole("toolbar", { name: "畫布工具" })
    .getByRole("button", { name: "搜尋" });
  await search.click();
  await page.getByRole("searchbox", { name: "搜尋" }).fill("週末");
  await expand(
    page,
    "desktop-flow-search",
    page.locator(".fl-search-pop"),
    search,
  );
  await page.keyboard.press("Escape");
  await page.locator('[data-card="4"] .fl-card-head').click();
  await expand(
    page,
    "desktop-flow-settings",
    page.getByRole("complementary", { name: "卡片設定" }),
  );
  await page
    .getByRole("button", { name: "Bot", exact: false })
    .first()
    .isVisible();
  await page.getByRole("button", { name: "關閉設定" }).click();
  // the 定時 trigger's 「什麼時候」, with its 進階 picker open
  await add.click();
  await page
    .getByRole("dialog", { name: "新增節點" })
    .getByRole("button", { name: "定時" })
    .click();
  const side = page.getByRole("complementary", { name: "卡片設定" });
  await side.getByRole("button", { name: "進階" }).click();
  const adv = side.getByRole("button", { name: "其他頻率", exact: true });
  await adv.click();
  await expand(
    page,
    "desktop-flow-timed-advanced",
    page.getByRole("listbox"),
    adv,
  );
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "關閉設定" }).click();
  await page.getByRole("button", { name: "執行紀錄" }).click();
  await drawerShot(page, "desktop-flow-runs");
  await page.keyboard.press("Escape");
  await name.click();
  await page.getByRole("menuitem", { name: "版本歷史" }).click();
  await drawerShot(page, "desktop-flow-versions");
  await page.keyboard.press("Escape");
  await name.click();
  await page.getByRole("menuitem", { name: "刪除工作流" }).click();
  await expand(
    page,
    "desktop-flow-delete",
    page.getByRole("dialog", { name: "刪除「Threads 晨報」？" }),
  );
  await expect(page.getByRole("dialog")).toBeVisible();
});
