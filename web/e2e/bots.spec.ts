import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

async function newBot(page: Page, template: string, name: string) {
  await page.goto("/#/manage/bot");
  await page.getByRole("button", { name: "新 Bot" }).click();
  await page.getByRole("button", { name: template }).click();
  await page.getByLabel("名字", { exact: true }).fill(name);
  await page.getByRole("button", { name: "建立" }).click();
  await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
  await expect(page.getByLabel("名字", { exact: true })).toHaveValue(name);
}

// FR-bot-5
test("create_bot_from_template", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1280, height: 800 });
  await newBot(page, "研究助理", "小研");
  await expect(page.getByLabel("指示")).not.toBeEmpty();
  await expect(
    page.getByRole("switch", { name: "檔案與指令", exact: true }),
  ).not.toBeChecked();
  // the browser has its own switch, on by default (FR-bot-16); the screen is not drawn yet
  await expect(
    page.getByRole("switch", { name: "瀏覽器", exact: true }),
  ).toBeChecked();
  // FR-bot-14: the description is edited next to the name and survives a reload
  await page.getByLabel("描述", { exact: true }).fill("幫我讀發票");
  await page.getByLabel("描述", { exact: true }).blur();
  await page.reload();
  await expect(page.getByLabel("描述", { exact: true })).toHaveValue(
    "幫我讀發票",
  );
  await page.screenshot({ path: `${SCREENS}/bot-page.png`, fullPage: true });

  // a second Bot with the same name (any case) is refused
  await page.goto("/#/manage/bot");
  await page.getByRole("button", { name: "新 Bot" }).click();
  await page.getByLabel("名字", { exact: true }).fill("小研");
  await page.getByRole("button", { name: "建立" }).click();
  await expect(page.getByText("已經有叫 小研 的 Bot")).toBeVisible();
  await page.getByRole("button", { name: "取消" }).click();

  await newBot(page, "客服助理", "小客");
  await page.goto("/#/manage/bot");
  await expect(page.getByRole("link", { name: "小研" })).toBeVisible();
  await expect(page.getByRole("link", { name: "小客" })).toBeVisible();
  await expect(page.getByText("所有 Bot 的預設")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/bots.png` });

  await page.goto("/#/");
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  await expect(rail.getByRole("link", { name: "小研" })).toBeVisible();
  await expect(rail.getByRole("link", { name: "小客" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/rail.png` });
});

test("face_reroll_changes_face", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1280, height: 800 });
  await newBot(page, "空白", "捏臉測試");
  await page.getByRole("button", { name: "捏臉" }).click();
  const preview = page.getByTestId("face-preview");
  const before = await preview.getAttribute("data-face");
  await page.getByRole("button", { name: "再捏一次", exact: true }).click();
  const after = await preview.getAttribute("data-face");
  expect(after).not.toBe(before);
  await page.screenshot({ path: `${SCREENS}/face.png` });
  await page.getByRole("button", { name: "完成", exact: true }).click();
  await expect(preview).toBeHidden();
  const res = await context.request.get("/api/bots");
  const { bots } = (await res.json()) as {
    bots: { name: string; face: unknown }[];
  };
  const saved = bots.find((b) => b.name === "捏臉測試");
  expect(saved?.face).toEqual(JSON.parse(after ?? "null"));
});

// FR-bot-20
test("bot_setting_override_and_reset", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1280, height: 800 });
  await newBot(page, "空白", "設定測試");
  const advanced = page.getByRole("button", { name: /進階/ });
  await advanced.click();
  const steps = page.getByLabel("步數上限", { exact: true });
  await expect(steps).toHaveValue("8000");
  await steps.fill("5");
  await steps.blur();
  await expect(advanced).toContainText("有 1 項跟預設不同");
  await page.reload();
  await page.getByRole("button", { name: /進階/ }).click();
  await expect(page.getByLabel("步數上限", { exact: true })).toHaveValue("5");
  await page.getByRole("button", { name: "還原 步數上限" }).click();
  await expect(page.getByLabel("步數上限", { exact: true })).toHaveValue(
    "8000",
  );
  await expect(page.getByRole("button", { name: /進階/ })).not.toContainText(
    "跟預設不同",
  );

  try {
    // the shared default is inherited until the Bot sets its own value
    await page.goto("/#/manage/bot/default");
    await page.getByRole("button", { name: /進階/ }).click();
    await page.getByLabel("步數上限", { exact: true }).fill("2");
    await page.getByLabel("步數上限", { exact: true }).blur();
    await expect(page.getByRole("button", { name: /進階/ })).toContainText(
      "有 1 項改過",
    );
    await page.goto("/#/manage/bot");
    await page.getByRole("link", { name: "設定測試" }).click();
    await page.getByRole("button", { name: /進階/ }).click();
    await expect(page.getByLabel("步數上限", { exact: true })).toHaveValue("2");
  } finally {
    // the default is shared by every later spec: put it back
    await context.request.delete("/api/settings/bot.max_steps?bot=default");
  }
});
