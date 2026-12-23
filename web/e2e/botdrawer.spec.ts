import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { fakeService, login, phoneHome, SCREENS } from "./helpers";

/** The Bot settings slide-out, the 新增 dialog and the phone's Bot list (#252). */

const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

type Fake = Awaited<ReturnType<typeof fakeService>>;

/** A service with a tested model list, so the pickers have something to pick. */
async function service(context: BrowserContext, name: string, svc: Fake) {
  const r = await context.request.post("/api/providers", {
    data: { name, protocol: "openai", base_url: svc.url },
  });
  const { id } = (await r.json()) as { id: number };
  await context.request.post(`/api/providers/${id}/test`);
  return id;
}

async function bot(context: BrowserContext, name: string, pinned = false) {
  const r = await context.request.post("/api/bots", { data: { name } });
  const { id } = (await r.json()) as { id: number };
  if (pinned)
    await context.request.put(`/api/bots/${id}`, { data: { pinned: true } });
  return id;
}

/** A Bot with one exchange in its first thread, and two more Bots beside it. */
async function scene(context: BrowserContext, page: Page, tag: string) {
  const svc = await fakeService({ rich: "**番茄炒蛋吐司**：先炒番茄。" });
  const a = await service(context, `服務甲${tag}`, svc);
  const b = await service(context, `服務乙${tag}`, svc);
  const main = await bot(context, `主角${tag}`, true);
  await bot(context, `同事${tag}`, true);
  await bot(context, `文案${tag}`);
  const ref = (provider_id: number) => ({
    provider_id,
    model: "m",
    thinking: "auto",
  });
  await context.request.put(`/api/bots/${main}/models`, {
    data: { main: ref(a), fallbacks: [] },
  });
  await context.request.put(`/api/bots/${main}`, {
    data: { instructions: "你是生活助理，回答簡短、先給結論。" },
  });
  await page.goto(`/#/chat/${main}`);
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
  await page.getByLabel("訊息").fill("請排版");
  await page.getByLabel("訊息").press("Enter");
  await expect(page.locator(".reply .text")).toContainText("番茄");
  return { svc, main, b };
}

// FR-bot-15
test("drawer_changes_model_without_leaving_chat", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  const { svc, b } = await scene(context, page, "桌");
  try {
    const url = page.url();
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    const drawer = page.getByRole("dialog", { name: "Bot 設定" });
    await expect(drawer).toBeVisible();
    const box = await drawer.boundingBox();
    // layout widths come back as floats (439.99994): compare to the half pixel
    expect(box?.width).toBeCloseTo(440, 0);

    // the instructions save when the box loses focus
    const text = drawer.getByLabel("指示");
    await expect(text).toHaveValue(/生活助理/);
    await text.fill("你是生活助理，回答簡短。");
    await text.blur();
    await expect(page.getByText("已儲存：指示")).toBeVisible();

    // the model: pick the other service; the chat stays where it is
    await drawer.getByRole("button", { name: "主要模型" }).click();
    await page.getByLabel("找模型或服務").fill("服務乙桌");
    await page.keyboard.press("Enter");
    await expect(page.getByText("已儲存：模型改成 服務乙桌")).toBeVisible();
    await expect(
      drawer.getByRole("button", { name: "主要模型" }),
    ).toContainText("服務乙桌");
    await drawer.getByLabel("檔案與指令").click();
    await expect(page.getByText(/已儲存：檔案與指令(開啟|關閉)/)).toBeVisible();
    expect(page.url()).toBe(url);
    expect(b).toBeGreaterThan(0);
    await page.screenshot({ path: `${SCREENS}/drawer.png` });

    // the full settings page is one click away; Esc closes the panel
    await expect(
      drawer.getByRole("link", { name: /完整設定/ }),
    ).toHaveAttribute("href", /#\/manage\/bot\/\d+$/);
    await page.keyboard.press("Escape");
    await expect(drawer).toHaveCount(0);
    await page.getByRole("button", { name: /設定$/ }).first().click();
    await expect(drawer).toBeVisible();
    // clicking outside closes it too
    await page.mouse.click(300, 500);
    await expect(drawer).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("drawer_is_a_full_screen_sheet_on_a_phone", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(PHONE);
  const { svc } = await scene(context, page, "機");
  try {
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    const drawer = page.getByRole("dialog", { name: "Bot 設定" });
    await expect(drawer).toBeVisible();
    await page.waitForTimeout(300);
    const box = await drawer.boundingBox();
    expect(box?.width).toBe(PHONE.width);
    expect(box?.height).toBe(PHONE.height);
    await page.screenshot({ path: `${SCREENS}/drawer-phone.png` });
    await drawer.getByRole("button", { name: "關閉", exact: true }).click();
    await expect(drawer).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

// FR-bot-5
test("new_dialog_makes_a_bot_and_opens_its_chat", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  const { svc } = await scene(context, page, "新");
  try {
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "新增" }).click();
    await page.getByRole("menuitem", { name: "新增 Bot" }).click();
    const dlg = page.getByRole("dialog", { name: "新增" });
    await expect(dlg).toBeVisible();
    await dlg.getByRole("button", { name: /研究助理/ }).click();
    const name = dlg.getByLabel("名字");
    // no name yet: the template's name is not used, start waits for one
    await expect(name).toHaveValue("");
    await expect(dlg.getByRole("button", { name: /開始聊天/ })).toBeDisabled();
    await expect(dlg.getByLabel("模型")).toContainText("跟預設一樣");
    await page.screenshot({ path: `${SCREENS}/new-bot.png` });
    // a name already taken is refused
    await name.fill("主角新");
    await expect(dlg.getByText("已經有叫 主角新 的 Bot")).toBeVisible();
    await expect(dlg.getByRole("button", { name: /開始聊天/ })).toBeDisabled();
    await name.fill("研究員新");
    await dlg.getByRole("button", { name: /開始聊天/ }).click();
    await expect(dlg).toHaveCount(0);
    await expect(page).toHaveURL(/#\/chat\/\d+(\/\d+)?$/);
    await expect(page.locator(".top .bot-pill-name")).toHaveText("研究員新");
  } finally {
    await svc.stop();
  }
});

test("new_dialog_makes_a_group_chat", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  const { svc } = await scene(context, page, "群");
  try {
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "新增" }).click();
    await page.getByRole("menuitem", { name: "群組聊天" }).click();
    const dlg = page.getByRole("dialog", { name: "新增" });
    await expect(dlg.getByRole("tab", { name: "群組聊天" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await dlg.getByLabel("群組名字").fill("週會群");
    const go = dlg.getByRole("button", { name: /開始聊天/ });
    await dlg.getByRole("checkbox", { name: "主角群" }).click();
    await expect(go).toBeDisabled();
    await dlg.getByRole("checkbox", { name: "同事群" }).click();
    await expect(go).toBeEnabled();
    await page.screenshot({ path: `${SCREENS}/new-group.png` });
    await go.click();
    await expect(dlg).toHaveCount(0);
    await expect(page).toHaveURL(/#\/chat\/\d+(\/\d+)?$/);
    await expect(page.locator(".top .bot-pill-name")).toHaveText("週會群");
  } finally {
    await svc.stop();
  }
});

test("phone_home_is_a_bot_list", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(PHONE);
  const { svc, main } = await scene(context, page, "手");
  try {
    await phoneHome(page);
    await expect(page.getByRole("heading", { name: "AnyBot" })).toBeVisible();
    await expect(page.getByLabel("搜尋 Bot 和對話")).toBeVisible();
    const row = page.getByRole("link", { name: /主角手/ });
    await expect(row).toContainText("剛剛");
    await expect(page.getByRole("link", { name: /文案手/ })).toContainText(
      "還沒聊過",
    );
    await page.getByLabel("搜尋 Bot 和對話").fill("同事手");
    await expect(page.getByRole("link", { name: /主角手/ })).toHaveCount(0);
    await page.getByLabel("搜尋 Bot 和對話").fill("");
    await page.screenshot({ path: `${SCREENS}/phone-home.png` });

    await row.click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${main}/\\d+$`));
    await expect(page.locator(".reply .text")).toContainText("番茄");
    await page.screenshot({ path: `${SCREENS}/phone-chat.png` });
    const sheet = page.getByRole("dialog", { name: "Bot 設定" });
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    await expect(sheet).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(sheet).toHaveCount(0);

    await page.getByRole("button", { name: "返回 Bot 列表" }).click();
    await expect(page.getByRole("heading", { name: "AnyBot" })).toBeVisible();
    await expect(page).toHaveURL(/#\/$/);
  } finally {
    await svc.stop();
  }
});
