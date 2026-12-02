import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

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

// FR-chat-12
test("send_and_stream", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "聊天甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "聊天甲");
    await expect(page.getByLabel("訊息")).toHaveAttribute(
      "placeholder",
      "傳訊息給 聊天甲",
    );
    await say(page, "嗨");
    await expect(page.locator(".bubble")).toHaveText("嗨");
    // the first piece is on screen while the rest is still on its way
    await expect(reply(page)).toHaveText("你好，");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await page.locator(".msg-row:not(.user) .msg-more").first().click();
    await expect(page.locator(".msg-info")).toContainText("m ·");
    await expect(page.locator(".msg-info")).toContainText("7 token");
    await page.keyboard.press("Escape");
    await page.mouse.click(5, 5);
    await expect(page.locator(".mood")).toContainText("完成");

    await say(page, "再說一次");
    await expect(page.locator(".reply .text")).toHaveCount(2);
    await page.screenshot({ path: `${SCREENS}/chat.png` });

    // a phone-sized reload reads the history back
    await page.setViewportSize({ width: 390, height: 844 });
    await page.reload();
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(page.locator(".reply .text").first()).toHaveText(
      "你好，這是回答",
    );
    await page.screenshot({ path: `${SCREENS}/chat-mobile.png` });
  } finally {
    await svc.stop();
  }
});

test("stop_midway", async ({ page, context }) => {
  const svc = await fakeService({ pause: 20_000 });
  try {
    await login(context);
    await makeBot(context, "聊天乙", [svc]);
    await openChat(page, "聊天乙");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await expect(page.locator(".mood")).toContainText(
      /正在寫回覆|正在整理回答/,
    );
    await page.getByRole("button", { name: "停止" }).click();
    await expect(page.locator(".reply .meta")).toContainText("已停止");
    await expect(reply(page)).toHaveText("第一段");
    await expect(page.getByRole("button", { name: "停止" })).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("queued_interject_runs_next", async ({ page, context }) => {
  const svc = await fakeService({ pause: 1500 });
  try {
    await login(context);
    await makeBot(context, "聊天丙", [svc]);
    await openChat(page, "聊天丙");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await say(page, "第二句");
    await expect(page.locator(".queued")).toContainText("已排入「第二句」");
    // the queued message becomes a bubble and gets its own answer
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(page.locator(".queued")).toHaveCount(0);
    await expect(reply(page).first()).toHaveText("第一段收尾");
    await expect(reply(page).nth(1)).toHaveText("你好，這是回答");
    expect(svc.asked.at(-1)).toContain("第二句");
  } finally {
    await svc.stop();
  }
});

test("immediate_interject_restarts", async ({ page, context }) => {
  const svc = await fakeService({ pause: 20_000 });
  try {
    await login(context);
    await makeBot(context, "聊天丁", [svc]);
    await openChat(page, "聊天丁");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    const box = page.getByLabel("訊息");
    await box.fill("改問這個");
    await box.press("Control+Enter");
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(reply(page).nth(1)).toHaveText("你好，這是回答");
    await expect(reply(page).first()).toHaveText("第一段");
    await expect(page.locator(".reply .meta").first()).toContainText("已停止");
    await expect(page.locator(".queued")).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("fallback_to_second_service", async ({ page, context }) => {
  const bad = await fakeService({ fail: true });
  const good = await fakeService();
  try {
    await login(context);
    await makeBot(context, "聊天戊", [bad, good]);
    await openChat(page, "聊天戊");
    await say(page, "嗨");
    await expect(page.locator(".reply .note")).toContainText("金鑰不能用");
    await expect(reply(page)).toHaveText("你好，這是回答");
    expect(good.asked).toHaveLength(1);
  } finally {
    await bad.stop();
    await good.stop();
  }
});
