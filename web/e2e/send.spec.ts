import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const box = (page: Page) => page.getByLabel("訊息");

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

async function say(page: Page, text: string) {
  await box(page).fill(text);
  await box(page).press("Enter");
}

test("bubble_shows_sending_then_queued_then_interjected", async ({
  page,
  context,
}) => {
  const svc = await fakeService({ pause: 6000 });
  try {
    await login(context);
    await makeBot(context, "泡甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "泡甲");
    // hold the POST back to see the first state
    let release: () => void = () => {};
    const gate = new Promise<void>((r) => {
      release = r;
    });
    let hold = true;
    await page.route("**/api/threads/*/messages", async (route) => {
      if (hold && route.request().method() === "POST") await gate;
      await route.continue();
    });
    await say(page, "慢慢說");
    await expect(page.locator(".msg-pending .bubble-state")).toHaveText(
      "傳送中…",
    );
    await page.screenshot({ path: `${SCREENS}/bubble-sending.png` });
    hold = false;
    release();
    await expect(page.locator(".reply .text")).toHaveText("第一段");

    // a second message while the Bot works is queued: faint bubble and a row above the input
    await say(page, "排隊的話");
    const queued = page.locator("[data-queued]");
    await expect(queued.first()).toBeVisible();
    await expect(page.locator(".bubble-state")).toHaveText(
      "排隊中，這輪做完再處理",
    );
    const rowBox = await page.locator("p.queued").boundingBox();
    const inputBox = await page.locator(".composer").boundingBox();
    expect((rowBox?.y ?? 0) + (rowBox?.height ?? 0)).toBeLessThanOrEqual(
      inputBox?.y ?? 0,
    );
    await page.screenshot({ path: `${SCREENS}/queued-above-input.png` });

    // interject from the arrow menu: the text is not queued first
    await box(page).fill("馬上改");
    await page.getByRole("button", { name: "更多送法" }).click();
    await expect(
      page.getByRole("menuitem", { name: "立刻插話" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/send-arrow-menu.png` });
    await page.getByRole("menuitem", { name: "立刻插話" }).click();
    await expect(box(page)).toHaveValue("");
    await expect(
      page.locator(".bubble.pending, .bubble", { hasText: "馬上改" }),
    ).toBeVisible();
  } finally {
    await svc.stop();
  }
});

test("stop_puts_queued_text_back", async ({ page, context }) => {
  const svc = await fakeService({ pause: 8000 });
  try {
    await login(context);
    await makeBot(context, "停甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "停甲");
    await say(page, "慢慢說");
    await expect(page.locator(".reply .text")).toHaveText("第一段");
    await say(page, "排隊甲");
    await say(page, "排隊乙");
    await expect(page.locator("p.queued")).toHaveCount(2);
    await box(page).fill("正在打");
    await page.getByRole("button", { name: "停止" }).click();
    await expect(box(page)).toHaveValue("排隊甲\n排隊乙\n正在打");
    await expect(page.locator("p.queued")).toHaveCount(0);
    await expect(page.locator(".reply .meta")).toContainText("已停止");
    // nothing became a new turn
    await expect(page.locator(".reply")).toHaveCount(1);
    await page.screenshot({ path: `${SCREENS}/stop-text-back.png` });
  } finally {
    await svc.stop();
  }
});

test("long_press_send_interjects", async ({ browser }) => {
  const svc = await fakeService({ pause: 8000 });
  const context = await browser.newContext({
    hasTouch: true,
    isMobile: true,
    viewport: { width: 390, height: 844 },
  });
  try {
    await login(context);
    await makeBot(context, "按甲", [svc]);
    const page = await context.newPage();
    await page.goto("/#/");
    await page.getByRole("button", { name: "選單" }).click();
    await rail(page).getByRole("link", { name: "按甲" }).click();
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page
      .getByRole("button", { name: "關閉選單" })
      .click({ position: { x: 360, y: 400 } });
    await box(page).fill("慢慢說");
    await page.getByRole("button", { name: "送出" }).tap();
    await expect(page.locator(".reply .text")).toHaveText("第一段");
    await box(page).fill("長按送出");
    const b = await page.getByRole("button", { name: "送出" }).boundingBox();
    const x = (b?.x ?? 0) + (b?.width ?? 0) / 2;
    const y = (b?.y ?? 0) + (b?.height ?? 0) / 2;
    const cdp = await context.newCDPSession(page);
    const touch = (
      type: "touchStart" | "touchEnd",
      points: { x: number; y: number }[],
    ) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points });
    await touch("touchStart", [{ x, y }]);
    await page.waitForTimeout(700);
    await touch("touchEnd", []);
    // an interject (not a plain queue): the queue never shows it for long
    await expect(box(page)).toHaveValue("");
    await expect(
      page.locator(".msg-row.user .bubble", { hasText: "長按送出" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/long-press-send.png` });
  } finally {
    await context.close();
    await svc.stop();
  }
});

test("enter_before_the_thread_is_ready_still_sends", async ({
  page,
  context,
}) => {
  const svc = await fakeService();
  try {
    await login(context);
    const bot = await makeBot(context, "早送", [svc]);
    // hold the history back so the chat is still loading when Enter is pressed
    let release = () => {};
    const held = new Promise<void>((r) => {
      release = r;
    });
    await page.route(/\/api\/threads\/\d+\/messages(\?.*)?$/, async (route) => {
      if (route.request().method() !== "GET") return route.continue();
      await held;
      return route.continue();
    });
    await page.goto(`/#/chat/${bot}`);
    const box = page.getByLabel("訊息");
    await box.fill("太快了");
    await box.press("Enter");
    await expect(page.locator(".bubble")).toHaveText("太快了");
    release();
    await expect(page.locator(".reply .text")).toHaveText("你好，這是回答");
    await expect(page.locator(".bubble")).toHaveCount(1);
    expect(svc.asked.length).toBe(1);
  } finally {
    await svc.stop();
  }
});
