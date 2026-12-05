import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, realBot, SCREENS } from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  await rail.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

const reply = (page: Page) => page.locator(".reply .text");

const LONG = "請用繁體中文寫一篇至少兩千字的文章，介紹台北的歷史。";

// FR-chat-12
test("send_and_stream", async ({ page, context }) => {
  await login(context);
  await realBot(context, "聊天甲");
  await page.setViewportSize({ width: 1440, height: 900 });
  await openChat(page, "聊天甲");
  await expect(page.getByLabel("訊息")).toHaveAttribute(
    "placeholder",
    "傳訊息給 聊天甲",
  );
  await say(page, "嗨，請用一句話回我");
  await expect(page.locator(".bubble")).toHaveText("嗨，請用一句話回我");
  // an answer streams in and then finishes
  await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  await expect(page.locator(".mood")).toContainText("完成", {
    timeout: 60_000,
  });
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await expect(page.locator(".msg-info")).toContainText("husky");
  await expect(page.locator(".msg-info")).toContainText(/[1-9]\d* token/);
  await page.keyboard.press("Escape");
  await page.mouse.click(5, 5);

  await say(page, "再說一次");
  await expect(page.locator(".reply .text")).toHaveCount(2, {
    timeout: 60_000,
  });
  await page.screenshot({ path: `${SCREENS}/chat.png` });

  // a phone-sized reload reads the history back
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload();
  await expect(page.locator(".bubble")).toHaveCount(2);
  await expect(page.locator(".reply .text").first()).not.toHaveText("");
  await page.screenshot({ path: `${SCREENS}/chat-mobile.png` });
});

test("stop_midway", async ({ page, context }) => {
  await login(context);
  await realBot(context, "聊天乙");
  await openChat(page, "聊天乙");
  await say(page, LONG);
  await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  // act on the first visible token: the answer is long, so it is still streaming
  await page.getByRole("button", { name: "停止" }).click();
  await expect(page.locator(".reply .meta")).toContainText("已停止");
  await expect(reply(page)).not.toHaveText("");
  await expect(page.getByRole("button", { name: "停止" })).toHaveCount(0);
});

test("queued_interject_runs_next", async ({ page, context }) => {
  await login(context);
  await realBot(context, "聊天丙");
  await openChat(page, "聊天丙");
  await say(page, LONG);
  await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  await say(page, "第二句");
  await expect(page.locator(".queued")).toContainText("已排入「第二句」");
  // the queued message becomes a bubble and gets its own answer
  await expect(page.locator(".queued")).toHaveCount(0, { timeout: 120_000 });
  await expect(page.locator(".bubble")).toHaveCount(2);
  await expect(reply(page)).toHaveCount(2, { timeout: 120_000 });
  await expect(reply(page).nth(1)).not.toHaveText("", { timeout: 60_000 });
  // the first answer ran to its end: it is not marked as stopped
  await expect(page.locator(".reply .meta")).toHaveCount(0);
});

test("immediate_interject_restarts", async ({ page, context }) => {
  await login(context);
  await realBot(context, "聊天丁");
  await openChat(page, "聊天丁");
  await say(page, LONG);
  await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  const box = page.getByLabel("訊息");
  await box.fill("改問這個，請用一句話回");
  await box.press("Control+Enter");
  await expect(page.locator(".bubble")).toHaveCount(2);
  await expect(reply(page).nth(1)).not.toHaveText("", { timeout: 60_000 });
  await expect(page.locator(".reply .meta").first()).toContainText("已停止");
  await expect(page.locator(".queued")).toHaveCount(0);
});

test("fallback_to_second_service", async ({ page, context }) => {
  const bad = await fakeService({ fail: true });
  try {
    await login(context);
    await makeBot(context, "聊天戊", [bad, "husky"]);
    await openChat(page, "聊天戊");
    await say(page, "嗨");
    await expect(page.locator(".reply .note")).toContainText("金鑰不能用");
    await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  } finally {
    await bad.stop();
  }
});
