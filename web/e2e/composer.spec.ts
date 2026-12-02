import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const box = (page: Page) => page.getByLabel("訊息");

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

test("composer_height_is_40_percent", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "高甲", [svc]);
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
    await svc.stop();
  }
});

test("arrow_up_recalls_last_message", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "上甲", [svc]);
    await openChat(page, "上甲");
    await box(page).fill("第一句");
    await box(page).press("Enter");
    await expect(page.locator(".reply .meta")).toHaveCount(1);
    await box(page).fill("第二句");
    await box(page).press("Enter");
    await expect(page.locator(".reply .meta")).toHaveCount(2);
    await box(page).press("ArrowUp");
    await expect(box(page)).toHaveValue("第二句");
    // with text in the box the arrow only moves the caret
    await box(page).press("ArrowUp");
    await expect(box(page)).toHaveValue("第二句");
  } finally {
    await svc.stop();
  }
});

test("draft_saved_after_pause_and_restored", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "稿甲", [svc]);
    await openChat(page, "稿甲");
    const url = page.url();
    const id = url.split("/").pop();
    await box(page).fill("寫到一半");
    // not saved before the 1.5 second pause
    const early = await context.request.get(`/api/threads/${id}/draft`);
    expect(((await early.json()) as { text: string }).text).toBe("");
    await expect
      .poll(async () => {
        const r = await context.request.get(`/api/threads/${id}/draft`);
        return ((await r.json()) as { text: string }).text;
      })
      .toBe("寫到一半");
    // another device (a new page, nothing in local storage) sees it
    const other = await context.newPage();
    await other.goto(url);
    await expect(box(other)).toHaveValue("寫到一半");
    await other.close();
    // sending clears it
    await box(page).press("Enter");
    await expect(page.locator(".reply .meta")).toHaveCount(1);
    await expect
      .poll(async () => {
        const r = await context.request.get(`/api/threads/${id}/draft`);
        return ((await r.json()) as { text: string }).text;
      })
      .toBe("");
    await page.reload();
    await expect(box(page)).toHaveValue("");
  } finally {
    await svc.stop();
  }
});

test("ctrl_digit_switches_bot", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "鍵甲", [svc]);
    await makeBot(context, "鍵乙", [svc]);
    await page.goto("/#/");
    await expect(rail(page).getByRole("link", { name: "鍵乙" })).toBeVisible();
    await page.keyboard.press("Control+1");
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const first = page.url();
    await page.keyboard.press("Control+2");
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    expect(page.url()).not.toBe(first);
    await page.keyboard.press("Control+1");
    await expect(page).toHaveURL(first);
    // a digit past the last Bot does nothing
    await page.keyboard.press("Control+9");
    await expect(page).toHaveURL(first);
  } finally {
    await svc.stop();
  }
});

test("last_viewed_thread_restored", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "記甲", [svc]);
    await openChat(page, "記甲");
    const first = page.url();
    await rail(page).getByRole("button", { name: "新對話" }).click();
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
    await svc.stop();
  }
});
