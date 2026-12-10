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

// FR-chat-10
test("bubble_shows_sending_then_queued_then_interjected", async ({
  page,
  context,
}) => {
  const svc = await fakeService({ hold: true });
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

    // a message sent the "after this turn" way while the Bot works is queued:
    // faint bubble and a row above the input
    await box(page).fill("排隊的話");
    await page.getByRole("button", { name: "更多送法" }).click();
    await expect(
      page.getByRole("menuitem", { name: "做完這輪再說" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/send-arrow-menu.png` });
    await page.getByRole("menuitem", { name: "做完這輪再說" }).click();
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

    // plain Enter while the Bot works cuts in at once: the text is not queued
    await say(page, "馬上改");
    await expect(box(page)).toHaveValue("");
    await expect(page.locator("p.queued", { hasText: "馬上改" })).toHaveCount(
      0,
    );
    await expect(
      page.locator(".bubble.pending, .bubble", { hasText: "馬上改" }),
    ).toBeVisible();
  } finally {
    await svc.stop();
  }
});

// FR-chat-15
test("stop_puts_queued_text_back", async ({ page, context }) => {
  const svc = await fakeService({ hold: true });
  try {
    await login(context);
    await makeBot(context, "停甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "停甲");
    await say(page, "慢慢說");
    await expect(page.locator(".reply .text")).toHaveText("第一段");
    for (const t of ["排隊甲", "排隊乙"]) {
      await box(page).fill(t);
      await box(page).press("Control+Enter");
    }
    await expect(page.locator("p.queued")).toHaveCount(2);
    await box(page).fill("正在打");
    await page.getByRole("button", { name: "停止", exact: true }).click();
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

// FR-chat-14
test("tap_interjects_and_long_press_waits_for_the_turn", async ({
  browser,
}) => {
  const svc = await fakeService({ hold: true });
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
    await page.getByRole("link", { name: /按甲/ }).click();
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await box(page).fill("慢慢說");
    await page.getByRole("button", { name: "送出" }).tap();
    await expect(page.locator(".reply .text")).toHaveText("第一段");
    // a tap while the Bot works cuts in
    await box(page).fill("慢一點");
    await page.getByRole("button", { name: "立刻插話" }).tap();
    await expect(box(page)).toHaveValue("");
    await expect(
      page.locator(".msg-row.user .bubble", { hasText: "慢一點" }),
    ).toBeVisible();
    await expect(page.locator(".reply .text").last()).toHaveText("第一段");
    await box(page).fill("長按送出");
    const b = await page
      .getByRole("button", { name: "立刻插話" })
      .boundingBox();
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
    // a long press waits for the turn: it sits in the queue
    await expect(box(page)).toHaveValue("");
    await expect(
      page.locator("p.queued", { hasText: "長按送出" }),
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
  try {
    await login(context);
    const bot = await makeBot(context, "早送", ["husky"]);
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
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await expect(page.locator(".bubble")).toHaveCount(1);
  } finally {
    // the model is the real one: nothing to stop
  }
});
