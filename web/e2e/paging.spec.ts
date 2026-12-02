import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-paging-data");

const toTop = (page: Page) =>
  page.locator(".chat-scroll").evaluate((el) => {
    el.scrollTop = 0;
  });

test("history_loads_50_messages_and_more_when_scrolled_to_the_top", async ({
  browser,
}) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const svc = await fakeService();
  let server = await startServer(DIR);
  try {
    let ctx = await browser.newContext({ baseURL: server.url });
    await login(ctx);
    const bot = await makeBot(ctx, "長史乙", [svc]);
    const t = (await (
      await ctx.request.get(`/api/bots/${bot}/thread`)
    ).json()) as {
      id: number;
    };
    await ctx.close();
    await server.stop();
    // 60 rounds = 120 messages written straight into the log
    const db = new DatabaseSync(`${DIR}/anybot.db`);
    const add = db.prepare(
      "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, kind, actor, body, v) VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
    );
    const now = Date.now();
    for (let i = 1; i <= 60; i++) {
      const put = (
        kind: string,
        actor: string,
        body: object,
        turn: number | null,
      ) => add.run(now + i, bot, t.id, turn, kind, actor, JSON.stringify(body));
      put("chat.user", "user", { text: `問${i}` }, null);
      put("turn.started", "bot", { model: "m" }, i);
      put("text.done", "bot", { text: `答${i}` }, i);
      put("turn.ended", "bot", { reason: "done" }, i);
    }
    db.close();
    server = await startServer(DIR);
    ctx = await browser.newContext({ baseURL: server.url });
    await login(ctx);
    const page = await ctx.newPage();
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}/${t.id}`);
    // the newest 50 messages: rounds 36 to 60
    await expect(page.locator(".msg-row")).toHaveCount(50);
    await expect(page.locator(".bubble").first()).toHaveText("問36");
    await expect(page.locator(".bubble").last()).toHaveText("問60");
    await expect(page.getByText("載入更早的訊息")).toBeAttached();
    await page.screenshot({ path: `${SCREENS}/history-newest-50.png` });

    // scrolling to the top loads the 50 before, with no button to press
    await toTop(page);
    await expect(page.locator(".msg-row")).toHaveCount(100);
    await expect(page.locator(".bubble").first()).toHaveText("問11");
    // the message that was at the top is still where the eye was
    await expect(page.getByText("問36", { exact: true })).toBeInViewport();
    await page.screenshot({ path: `${SCREENS}/history-after-load.png` });

    await toTop(page);
    await expect(page.locator(".msg-row")).toHaveCount(120);
    await expect(page.locator(".bubble").first()).toHaveText("問1");
    await expect(page.getByText("載入更早的訊息")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/history-all-loaded.png` });
    await ctx.close();
  } finally {
    await server.stop();
    await svc.stop();
  }
});

test("search_names_and_scope", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    const a = await makeBot(context, "搜尋甲", [svc]);
    const b = await makeBot(context, "搜尋乙", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const [bot, title] of [
      [a, "報價討論"],
      [b, "報價流程"],
    ] as const) {
      const t = (await (
        await context.request.get(`/api/bots/${bot}/thread`)
      ).json()) as {
        id: number;
      };
      const r = await context.request.put(`/api/threads/${t.id}`, {
        data: { title },
      });
      expect(r.ok()).toBeTruthy();
    }
    await page.goto(`/#/chat/${a}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "搜尋", exact: true }).click();
    await page.getByLabel("搜尋對話").fill("報價");
    const hits = page
      .getByRole("list", { name: "搜尋結果" })
      .getByRole("button");
    // this Bot only, by default
    await expect(hits).toHaveCount(1);
    await expect(hits).toContainText("報價討論");
    await expect(hits).toContainText("對話名字相符");
    await page.screenshot({ path: `${SCREENS}/search-names-this-bot.png` });
    await page.getByText("全部 Bot", { exact: true }).click();
    await expect(hits).toHaveCount(2);
    await page.screenshot({ path: `${SCREENS}/search-names-all-bots.png` });
    // a name hit opens that thread, with no message to jump to
    await hits.filter({ hasText: "報價流程" }).click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${b}/\\d+$`));
  } finally {
    await svc.stop();
  }
});

test("title_is_first_words_without_a_summary_model", async ({
  page,
  context,
}) => {
  const svc = await fakeService();
  try {
    await login(context);
    const bot = await makeBot(context, "取名甲", [svc]);
    await page.goto(`/#/chat/${bot}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const box = page.getByLabel("訊息");
    const first = "請幫我把這份很長很長的季度報告整理成三個重點並且附上數字";
    await box.fill(first);
    await box.press("Enter");
    await expect(page.locator(".reply .text")).toHaveText("你好，這是回答");
    // the first 24 characters; the model is not asked for a title
    await expect(page.locator(".top .title")).toHaveText(
      Array.from(first).slice(0, 24).join(""),
    );
    expect(svc.asked.length).toBe(1);
  } finally {
    await svc.stop();
  }
});
