import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** One 「看過程」 line per answer: it opens and folds, and nothing spills sideways at any width. */

const ASK =
  "你講的這些不錯，可以加上科技圈新聞，出來之後我實測結果，這樣好像更好，然後除了經營自己頻道發文，還要海巡，這樣增加留言數量讓帳號熱起來";
const ANSWER =
  "沒驗證：我沒有確認帳號是否已註冊、名稱是否可用。每日時間也是估的，如果排不進去，先砍留言那 20 分鐘。";

const once = (s: { results: number }): Move =>
  s.results === 0
    ? { call: [{ name: "now", args: {} }], say: "我先看時間。" }
    : { say: ANSWER };

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

/** Whether anything in the chat column reaches past its right edge, or the page scrolls sideways. */
async function spills(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const out: string[] = [];
    const doc = document.documentElement;
    if (doc.scrollWidth > doc.clientWidth) out.push("page scrolls sideways");
    const col = document.querySelector(".chat-col")?.getBoundingClientRect();
    if (!col) return ["no chat column"];
    for (const el of document.querySelectorAll(
      ".bubble, .reply, .steps-line, .process, .step-line",
    )) {
      const r = el.getBoundingClientRect();
      if (r.right > col.right + 1 || r.left < col.left - 1)
        out.push(
          `${el.className} ${Math.round(r.left)}-${Math.round(r.right)}`,
        );
    }
    return out;
  });
}

for (const [w, h] of [
  [1440, 900],
  [770, 900],
  [390, 844],
] as const) {
  test(`看過程 opens and folds at ${w}px and nothing spills`, async ({
    page,
    context,
  }) => {
    await page.setViewportSize({ width: w, height: h });
    const svc = await loopService(once);
    await login(context);
    const bot = await loopBot(context, `寬度${w}`, svc);
    try {
      await page.goto(`/#/chat/${bot}`);
      await page.getByLabel("訊息").fill(ASK);
      await page.getByLabel("訊息").press("Enter");
      await expect(page.locator(".reply .text").last()).toContainText("沒驗證");
      // one line, nothing else above the answer
      const line = page
        .locator(".reply")
        .getByRole("button", { name: "看過程", exact: true });
      await expect(line).toHaveCount(1);
      await expect(page.locator(".process")).toHaveCount(0);
      expect(await spills(page)).toEqual([]);
      await page.screenshot({ path: `${SCREENS}/see-how-${w}.png` });
      // it opens: the step and what was said on the way are inside
      await line.click();
      await expect(line).toHaveAttribute("aria-expanded", "true");
      await expect(page.locator(".process .step-line")).toContainText("now");
      await expect(page.locator(".process")).toContainText("我先看時間");
      expect(await spills(page)).toEqual([]);
      await page.screenshot({ path: `${SCREENS}/see-how-${w}-open.png` });
      // and folds again
      await line.click();
      await expect(page.locator(".process")).toHaveCount(0);
    } finally {
      await context.request.delete(`/api/bots/${bot}`);
      await svc.stop();
    }
  });
}
