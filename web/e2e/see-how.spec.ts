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
      await expect(page.locator(".process .step-line")).toContainText(
        "看現在的時間",
      );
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

test("long replies keep the original lines and separate complete sentences", async ({
  page,
  context,
}) => {
  const text = [
    "我查了號牌標售公告，也對照了下載的試算表。這份表只列出重複號牌，沒有完整的標售底價，所以還要核對官方公告。車種只看「電動自小客」，其他車種不列入。",
    "查詢時，先把管轄單位改為全國，再把車牌類別設成電動自小客。部分資料雖然也列出相同的車牌字首，但起標日期不同，不能直接算進這次結果。",
    "還有一點要注意，公告日期和起標日期是兩個欄位。如果只用公告日期篩選，會把其他梯次一起算進來。以下只保留已經確認車種及起標時間的資料。",
    "\n\n**查詢條件**\n起標日期：12 月 15 日\n車種：電動自小客",
  ].join("");
  const svc = await loopService((s) =>
    s.results
      ? { say: text }
      : { call: [{ name: "now", args: {} }], say: "我先核對日期。" },
  );
  await login(context);
  const bot = await loopBot(context, "號牌查詢", svc);
  try {
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("只看電動自小客就好");
    await page.getByLabel("訊息").press("Enter");
    const reply = page.locator(".reply .text").last();
    await expect(reply).toContainText("車種：電動自小客");
    const blocks = reply.locator(".md > p");
    expect(await blocks.count()).toBeGreaterThanOrEqual(4);
    await expect(blocks.last()).toHaveCSS("white-space", "pre-line");
    for (const [width, height] of [
      [1440, 900],
      [390, 844],
    ] as const) {
      await page.setViewportSize({ width, height });
      await reply.scrollIntoViewIfNeeded();
      expect(await spills(page)).toEqual([]);
      await page.screenshot({ path: `${SCREENS}/reply-reading-${width}.png` });
    }
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
});
