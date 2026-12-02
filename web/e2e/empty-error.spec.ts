import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

test("empty_chat_says_hello_and_chips_send_their_text", async ({
  page,
  context,
}) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "空甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "空甲");
    await expect(
      page.getByRole("heading", { name: "嗨，我是空甲" }),
    ).toBeVisible();
    const chips = page.locator(".empty-chips button");
    await expect(chips).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/ds-empty.png` });
    const chatUrl = page.url();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("about:blank");
    await page.goto(chatUrl);
    await expect(page.locator(".empty-chat")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/ds-empty-phone.png` });
    await page.setViewportSize({ width: 1440, height: 900 });

    const text = (await chips.first().textContent()) ?? "";
    await chips.first().click();
    await expect(page.locator(".bubble", { hasText: text })).toBeVisible();
    await expect(page.locator(".reply .text")).toHaveText("你好，這是回答");
    await expect(page.locator(".empty-chat")).toHaveCount(0);
    expect(svc.asked.join(" ")).toContain(text);
  } finally {
    await svc.stop();
  }
});

test("rate_limit_card_offers_the_fallback_model", async ({ page, context }) => {
  const main = await fakeService({
    fail: true,
    failWith: { status: 429, code: "rate_limit_exceeded" },
  });
  const spare = await fakeService({
    // the client tries a rate-limited call 4 times before it gives up
    failAnswers: 4,
    failWith: { status: 429, code: "rate_limit_exceeded" },
  });
  try {
    await login(context);
    await makeBot(context, "限流", [main, spare]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "限流");
    await page.getByLabel("訊息").fill("幫我查明天台北天氣");
    await page.getByLabel("訊息").press("Enter");
    const card = page.locator(".err-card");
    await expect(card).toContainText("暫時沒空");
    await expect(card).toContainText("也可以先用備用模型回答這一題");
    await expect(card.getByRole("button", { name: "稍後重試" })).toBeVisible();
    await page.waitForTimeout(600); // the answer fades in; shoot it settled
    await page.screenshot({ path: `${SCREENS}/ds-error-card.png` });
    await card.getByRole("button", { name: /用備用模型（限流服務1）/ }).click();
    await expect(page.locator(".reply .text")).toHaveText("你好，這是回答");
    await expect(page.locator(".err-card")).toHaveCount(0);
    expect(spare.asked).toHaveLength(1);
  } finally {
    await main.stop();
    await spare.stop();
  }
});

test("login_error_card_retries_and_links_to_settings", async ({
  page,
  context,
}) => {
  const svc = await fakeService({ failFirst: 1 });
  try {
    await login(context);
    await makeBot(context, "金鑰甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "金鑰甲");
    await page.getByLabel("訊息").fill("你好");
    await page.getByLabel("訊息").press("Enter");
    const card = page.locator(".err-card");
    await expect(card).toContainText("的金鑰不能用");
    await expect(card.getByRole("button", { name: "去設定" })).toBeVisible();
    await card.getByRole("button", { name: "重試" }).click();
    await expect(page.locator(".reply .text")).toHaveText("你好，這是回答");
    await page.goto("/#/");
  } finally {
    await svc.stop();
  }
});

test("font_answer_serif_and_gensen", async ({ page, context }) => {
  const svc = await fakeService({
    say: "這是一段回答，用來比較字型。\n\n- 第一點\n- 第二點",
  });
  try {
    await login(context);
    await makeBot(context, "字型甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "字型甲");
    await page.getByLabel("訊息").fill("你好");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text")).toContainText("用來比較字型");
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: `${SCREENS}/font-answer-serif.png` });
    await page.addStyleTag({
      content: ":root { --font-answer: var(--font-ui) !important; }",
    });
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: `${SCREENS}/font-answer-gensen.png` });
  } finally {
    await svc.stop();
  }
});
