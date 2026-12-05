import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, openSwitcher, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const box = (page: Page) => page.getByLabel("訊息");

// real husky answers can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

// FR-chat-2
test("composer_height_is_40_percent", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "高甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "高甲");
    await box(page).fill(
      Array.from({ length: 60 }, (_, i) => `行${i}`).join("\n"),
    );
    const h = await box(page).evaluate(
      (el) => el.getBoundingClientRect().height,
    );
    expect(h).toBeGreaterThan(300);
    expect(h).toBeLessThanOrEqual(900 * 0.4 + 1);
    // more text than fits scrolls inside the box
    const scrolls = await box(page).evaluate(
      (el) => el.scrollHeight > el.clientHeight,
    );
    expect(scrolls).toBe(true);
    await page.screenshot({ path: `${SCREENS}/composer-tall.png` });
  } finally {
    // the model is the real one: nothing to stop
  }
});

// FR-chat-3
test("arrow_up_recalls_last_message", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "上甲", ["husky"]);
    await openChat(page, "上甲");
    await box(page).fill("第一句，請用一句話回");
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toHaveCount(1, {
      timeout: 60_000,
    });
    await box(page).fill("第二句，請用一句話回");
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toHaveCount(2, {
      timeout: 60_000,
    });
    await box(page).press("ArrowUp");
    await expect(box(page)).toHaveValue("第二句，請用一句話回");
    // with text in the box the arrow only moves the caret
    await box(page).press("ArrowUp");
    await expect(box(page)).toHaveValue("第二句，請用一句話回");
  } finally {
    // the model is the real one: nothing to stop
  }
});

const DRAFT = "請用一句話跟我打招呼";

// FR-chat-4, FR-thr-1
test("draft_saved_after_pause_and_restored", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "稿甲", ["husky"]);
    await openChat(page, "稿甲");
    const url = page.url();
    const id = url.split("/").pop();
    // the draft is a clear request: a bare 「寫到一半」 made husky ask back
    // (a question card instead of an answer)
    await box(page).fill(DRAFT);
    // not saved before the 1.5 second pause
    const early = await context.request.get(`/api/threads/${id}/draft`);
    expect(((await early.json()) as { text: string }).text).toBe("");
    await expect
      .poll(async () => {
        const r = await context.request.get(`/api/threads/${id}/draft`);
        return ((await r.json()) as { text: string }).text;
      })
      .toBe(DRAFT);
    // another device (a new page, nothing in local storage) sees it
    const other = await context.newPage();
    await other.goto(url);
    await expect(box(other)).toHaveValue(DRAFT);
    await other.close();
    // sending clears it
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toHaveCount(1, {
      timeout: 60_000,
    });
    await expect
      .poll(async () => {
        const r = await context.request.get(`/api/threads/${id}/draft`);
        return ((await r.json()) as { text: string }).text;
      })
      .toBe("");
    await page.reload();
    await expect(box(page)).toHaveValue("");
  } finally {
    // the model is the real one: nothing to stop
  }
});

// FR-chat-5
test("ctrl_digit_switches_bot", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "鍵甲", ["husky"]);
    await makeBot(context, "鍵乙", ["husky"]);
    await page.goto("/#/");
    await expect(rail(page).getByRole("link", { name: "鍵乙" })).toBeVisible();
    // the Bots in the order the rail lists them (other specs add some too)
    const hrefs = (
      await rail(page)
        .locator("a")
        .evaluateAll((as) => as.map((a) => a.getAttribute("href") ?? ""))
    ).filter((h) => /^#\/chat\/\d+$/.test(h));
    expect(hrefs.length).toBeGreaterThan(1);
    for (const n of [2, 1]) {
      await page.keyboard.press(`Control+${n}`);
      await expect(page).toHaveURL(
        new RegExp(`${hrefs[n - 1]}/\\d+$`.replace("#", "#")),
      );
    }
    // a digit past the last Bot does nothing
    const before = page.url();
    await page.keyboard.press("Control+9");
    if (hrefs.length < 9) await expect(page).toHaveURL(before);
  } finally {
    // the model is the real one: nothing to stop
  }
});

// FR-thr-2
test("last_viewed_thread_restored", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "記甲", ["husky"]);
    await openChat(page, "記甲");
    const first = page.url();
    await openSwitcher(page).then((box) =>
      box.getByRole("button", { name: "新對話" }).click(),
    );
    await expect(page).not.toHaveURL(first);
    const second = page.url();
    // go back to the first thread, leave, and come back through the rail
    const seen = (url: string) =>
      page.waitForResponse((r) =>
        r.url().endsWith(`/api/threads/${url.split("/").pop()}/viewed`),
      );
    let viewed = seen(first);
    await page.goto(first);
    await viewed;
    await page.goto("/#/");
    await rail(page).getByRole("link", { name: "記甲" }).click();
    await expect(page).toHaveURL(first);
    viewed = seen(second);
    await page.goto(second);
    await viewed;
    await page.goto("/#/");
    await rail(page).getByRole("link", { name: "記甲" }).click();
    await expect(page).toHaveURL(second);
  } finally {
    // the model is the real one: nothing to stop
  }
});
