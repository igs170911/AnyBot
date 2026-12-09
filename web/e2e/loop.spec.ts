import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS, seeHow } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The agent loop in the chat: steps, the cards, the length bar. */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

const BLOBS = path.resolve(import.meta.dirname, "../../target/e2e-data/blobs");

/** Every blob file in the shared server's folder, with when it was last written. */
function blobFiles(): Map<string, number> {
  const out = new Map<string, number>();
  if (!existsSync(BLOBS)) return out;
  for (const sub of readdirSync(BLOBS)) {
    const dir = path.join(BLOBS, sub);
    if (!statSync(dir).isDirectory()) continue;
    for (const f of readdirSync(dir)) {
      const p = path.join(dir, f);
      out.set(p, statSync(p).mtimeMs);
    }
  }
  return out;
}

/**
 * What the hourly clean-up does after 30 days (FR-act-6), to the blobs this
 * test wrote or used only: the other specs' blobs on the shared server stay.
 */
function expireBlobsSince(before: Map<string, number>) {
  for (const [p, at] of blobFiles()) {
    if (before.get(p) !== at) rmSync(p, { force: true });
  }
}

/** Ask for `name` once with `args`, then answer. */
const once =
  (name: string, args: unknown, answer: string) =>
  (s: { results: number }): Move =>
    s.results === 0
      ? { call: [{ name, args }], say: "我來看看。" }
      : { say: answer };

// The first-use tips pop up over the reply (the hover that opens its menu
// would land on the tip) and over the box: in these specs they are read already.
test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

async function openSteps(page: Page) {
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
}

// FR-chat-12, FR-loop-3
test("steps are folded until 顯示步驟 and show one line per tool", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(once("now", {}, "現在是下午了。"));
  await login(context);
  const bot = await loopBot(context, "步驟Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(page.locator(".reply .text").last()).toContainText("下午");
  await expect(page.locator(".steps")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/loop-steps.png` });
  await openSteps(page);
  const line = page.locator(".step-line");
  await expect(line).toHaveCount(1);
  await expect(line).toContainText("now");
  await expect(line.getByText("完成")).toBeVisible();
  await expect(line).toHaveAttribute("title", /UTC/);
  await line.click();
  await expect(page.locator(".step-result")).toContainText("UTC");
  // the whole prompt of the step sits under its result (FR-loop-3)
  await expect(page.locator(".step-prompt-text")).toContainText("現在幾點");
  await page.screenshot({ path: `${SCREENS}/loop-steps-open.png` });
  // the model saw the tool and then its result
  expect(svc.seen[0]?.tools).toContain("now");
  expect(svc.seen[1]?.results).toBe(1);
  await svc.stop();
});

test("steps on a phone", async ({ page, context }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const svc = await loopService(once("now", {}, "現在是下午了。"));
  await login(context);
  const bot = await loopBot(context, "手機步驟", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(page.locator(".reply .text").last()).toContainText("下午");
  await openSteps(page);
  await expect(page.locator(".step-line")).toHaveCount(1);
  await page.locator(".step-line").click();
  await expect(page.locator(".step-prompt-text")).toContainText("現在幾點");
  await page.screenshot({ path: `${SCREENS}/loop-steps-phone.png` });
  await svc.stop();
});

test("a prompt message past its 30 days shows 內容已過期", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(once("now", {}, "好了。"));
  await login(context);
  const bot = await loopBot(context, "過期Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  const before = blobFiles();
  // a message of 4 KiB or more is kept as a blob, not in the event (FR-act-3)
  await say(page, `長訊息 ${"字".repeat(2000)}`);
  await expect(page.locator(".reply .text").last()).toContainText("好了");
  expireBlobsSince(before);
  await openSteps(page);
  await page.locator(".step-line").first().click();
  const text = page.locator(".step-prompt-text");
  await expect(text).toContainText("內容已過期（保留 30 天）");
  await text.scrollIntoViewIfNeeded();
  await text.evaluate((el) => {
    el.scrollTop = el.scrollHeight;
  });
  await page.screenshot({ path: `${SCREENS}/prompt-expired.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload();
  await openSteps(page);
  await page.locator(".step-line").first().click();
  await expect(text).toContainText("內容已過期（保留 30 天）");
  await text.scrollIntoViewIfNeeded();
  await text.evaluate((el) => {
    el.scrollTop = el.scrollHeight;
  });
  await page.screenshot({ path: `${SCREENS}/prompt-expired-phone.png` });
  await svc.stop();
});

// FR-chat-13
test("the line above the box says which tool is running, and stop ends it", async ({
  page,
  context,
}) => {
  const svc = await loopService((s) =>
    s.results === 0
      ? { call: [{ name: "wait", args: { seconds: 30 } }], say: "我先等一下。" }
      : { say: "不該到這裡" },
  );
  await login(context);
  const bot = await loopBot(context, "中止Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "等一下");
  await expect(page.locator(".mood")).toContainText("正在使用 wait");
  await page.getByRole("button", { name: "停止", exact: true }).click();
  await expect(page.locator(".reply .meta")).toContainText("已停止");
  await openSteps(page);
  await expect(page.locator(".step-line").getByText("已停止")).toBeVisible();
  expect(svc.seen).toHaveLength(1);
  await svc.stop();
});

// FR-loop-8
test("the step limit pauses with a card and continue gives another round", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((_s, n) => ({
    call: [{ name: "wait", args: { seconds: 0.01 * (n + 1) } }],
  }));
  await login(context);
  const bot = await loopBot(context, "上限Bot", svc, { "bot.max_steps": 2 });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "一直做");
  const card = page.getByRole("region", { name: "步數上限" });
  await expect(card).toContainText("已經做了 2 步，要繼續嗎？");
  await page.screenshot({ path: `${SCREENS}/loop-limit-card.png` });
  const before = svc.seen.length;
  await card.getByRole("button", { name: "繼續" }).click();
  await expect(card).toContainText("已經做了 4 步");
  expect(svc.seen.length).toBeGreaterThan(before);
  await card.getByRole("button", { name: "停止", exact: true }).click();
  await expect(page.locator(".reply .meta")).toContainText("已停止");
  await expect(card).toHaveCount(0);
  await svc.stop();
});

const analysis = JSON.stringify({
  summary: "一直在讀同一個時間",
  tried: "連續問了三次現在幾點",
  why: "結果每次都一樣，沒有新資訊",
  methods: ["改問日期", "直接回答使用者", "請使用者提供時間"],
  need: "不需要",
});

test("being stuck shows the card; a method goes on", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s) => {
    if (s.stuck) return { say: analysis };
    if (s.user.includes("用方法 B")) return { say: "照方法 B，直接回答了。" };
    return { call: [{ name: "now", args: {} }] };
  });
  await login(context);
  const bot = await loopBot(context, "卡住Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  const card = page.getByRole("region", { name: "卡住了" });
  await expect(card).toContainText("一直在讀同一個時間");
  await expect(card.getByRole("button", { name: /用方法/ })).toHaveCount(3);
  await expect(card.getByRole("button", { name: "我來教你" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/loop-stuck-card.png` });
  await card.getByRole("button", { name: "用方法 B" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("方法 B");
  await expect(card).toHaveCount(0);
  await svc.stop();
});

test("when stuck, 我來教你 lets the user type what to do", async ({
  page,
  context,
}) => {
  const svc = await loopService((s) => {
    if (s.stuck) return { say: analysis };
    if (s.user.includes("先問使用者")) return { say: "好，我先問你。" };
    return { call: [{ name: "now", args: {} }] };
  });
  await login(context);
  const bot = await loopBot(context, "教學Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  const card = page.getByRole("region", { name: "卡住了" });
  await card.getByRole("button", { name: "我來教你" }).click();
  await card.getByLabel("告訴它該怎麼做").fill("先問使用者");
  await card.getByRole("button", { name: "送出" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("先問你");
  await svc.stop();
});

// FR-loop-12, FR-loop-13
test("the length bar shows the percent and 整理對話 makes the summary box", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(() => ({ say: "好的，記下了。" }), {
    // long enough for what it covers (a summary under 500 characters of a
    // long talk is written again, #293)
    summary: `目標：測試摘要\n已經做完的：聊了四輪\n${"細節".repeat(260)}`,
  });
  await login(context);
  const bot = await loopBot(context, "長度Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  // four rounds: more than the 6 messages always kept, so 整理對話 has
  // something older to cover
  for (const [i, t] of ["第一", "第二", "第三", "第四"].entries()) {
    await say(page, `${t}句，${"很長的話".repeat(600)}`);
    await expect(page.locator(".reply .text")).toHaveCount(i + 1);
    await expect(page.getByLabel("訊息")).toBeEnabled();
  }
  // a small gauge in the header; it opens the details and 整理對話
  const chip = page.locator(".ctx-chip");
  await expect(chip.locator(".ctx-pct")).toHaveText(/^[1-9]\d*%$/);
  await expect(chip).toHaveAttribute("aria-label", /^對話長度 \d+%$/);
  await chip.click();
  const pop = page.locator(".ctx-pop");
  await expect(pop).toContainText("對話長度");
  await page.screenshot({ path: `${SCREENS}/loop-context-bar.png` });
  await pop.getByRole("button", { name: "整理對話" }).click();
  const box = page.locator(".sum-box");
  // the summary folds into the answer before it: 「看過程」 shows it
  await expect(async () => {
    await seeHow(page);
    await expect(box).toBeVisible({ timeout: 1_000 });
  }).toPass({ timeout: 15_000 });
  await expect(box).toContainText("較早的對話已整理成摘要");
  await box.getByRole("button").click();
  await expect(box).toContainText("測試摘要");
  const after = await chip.locator(".ctx-pct").textContent();
  expect(parseInt(after ?? "", 10)).toBeGreaterThanOrEqual(0);
  await svc.stop();
});
