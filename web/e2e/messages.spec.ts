import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS, startServer } from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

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
const more = (page: Page, row: string) =>
  page.locator(`${row} .msg-more`).first();

// FR-chat-25, FR-chat-29
test("message_menu_copy_quote_and_hover_actions", async ({ page, context }) => {
  const svc = await fakeService({
    rich: "**粗** 文字\n\n| 名 | 數 |\n|---|---|\n| 甲 | 1 |\n| 乙 | 2 |",
  });
  try {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await login(context);
    await makeBot(context, "操作甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "操作甲");
    await say(page, "請排版");
    // no model line under the answer; it lives in the ⋯ menu
    await expect(page.locator(".reply .meta")).toHaveCount(0);
    await expect(page.locator(".reply")).not.toContainText("token");

    // hovering the answer shows the actions and the table row colour
    await page.locator(".reply .text").hover();
    await expect(
      page.locator(".hov").getByRole("button", { name: "存成記憶筆記" }),
    ).toBeVisible();
    await expect(page.locator(".hov .at")).toContainText(/[上下]午\d+:\d\d/);
    await page.locator(".md tbody tr").first().hover();
    const bg = await page
      .locator(".md tbody tr")
      .first()
      .locator("td")
      .first()
      .evaluate((el) => getComputedStyle(el).backgroundColor);
    const other = await page
      .locator(".md tbody tr")
      .nth(1)
      .locator("td")
      .first()
      .evaluate((el) => getComputedStyle(el).backgroundColor);
    expect(bg).not.toBe(other);

    // the ⋯ menu of the answer (the last one: it also offers regenerate)
    await page.locator(".reply .text").hover();
    await more(page, ".msg-row:not(.user)").click();
    const menu = page.locator(".msg-pop");
    await expect(menu.getByRole("menuitem")).toHaveText([
      "複製",
      "選取文字",
      "引用回覆",
      "複製成純文字",
      "排程這則",
      "重新產生",
      "從這裡開新對話",
    ]);
    await expect(menu.getByRole("menuitem", { name: /還原/ })).toHaveCount(0);
    await expect(menu.locator(".msg-info")).toContainText("m ·");
    await page.screenshot({ path: `${SCREENS}/msg-menu-reply.png` });
    await menu.getByRole("menuitem", { name: "複製成純文字" }).click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
      "粗 文字",
    );
    await page.locator(".reply .text").hover();
    await more(page, ".msg-row:not(.user)").click();
    await menu.getByRole("menuitem", { name: "複製", exact: true }).click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
      "**粗** 文字",
    );

    // the menu of my own message has no regenerate; quoting fills the input
    await page.locator(".msg-row.user").hover();
    await more(page, ".msg-row.user").click();
    await expect(page.locator(".msg-pop").getByRole("menuitem")).toHaveText([
      "複製",
      "選取文字",
      "引用回覆",
      "排程這則",
      "從這裡開新對話",
    ]);
    await page.screenshot({ path: `${SCREENS}/msg-menu-user.png` });
    await page.getByRole("menuitem", { name: "引用回覆" }).click();
    // like a chat app: a bar above the box says what is answered; the box stays empty
    await expect(page.locator(".reply-bar")).toContainText("回覆 你");
    await expect(page.locator(".reply-bar")).toContainText("請排版");
    await expect(page.getByLabel("訊息")).toHaveValue("");
    await page.getByLabel("訊息").pressSequentially("好的");
    await page.screenshot({ path: `${SCREENS}/msg-quote.png` });
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply-bar")).toHaveCount(0);
    const sent = page.locator(".msg-row.user .bubble").last();
    await expect(sent.locator(".bubble-quote")).toHaveText("請排版");
    await expect(sent).toContainText("好的");
    await expect(sent).not.toContainText(">");
    await page.waitForTimeout(500); // let the fade-in finish
    await page.screenshot({ path: `${SCREENS}/msg-quote-sent.png` });
  } finally {
    await svc.stop();
  }
});

test("menu_copy_works_on_a_page_without_clipboard_api", async ({
  page,
  context,
}) => {
  try {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    // a plain-http LAN page is not a secure context
    await page.addInitScript(() => {
      Object.defineProperty(window, "isSecureContext", { value: false });
    });
    await login(context);
    await makeBot(context, "操作己", ["husky"]);
    await openChat(page, "操作己");
    await say(page, "請只回「你好」兩個字");
    await expect(reply(page)).toContainText("你好", { timeout: 60_000 });
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    const shown = ((await reply(page).textContent()) ?? "").trim();
    await more(page, ".msg-row:not(.user)").click();
    await page.getByRole("menuitem", { name: "複製", exact: true }).click();
    await expect
      .poll(async () =>
        (await page.evaluate(() => navigator.clipboard.readText())).trim(),
      )
      .toContain(shown.slice(0, 2));
  } finally {
    // nothing to stop: the model is the real one
  }
});

// FR-chat-19
test("regenerate_keeps_old_version_and_switches", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "操作乙", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "操作乙");
    await say(page, "問題");
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    const first = ((await reply(page).textContent()) ?? "").trim();
    expect(first).not.toBe("");
    await expect(page.locator(".versions")).toHaveCount(0);

    await more(page, ".msg-row:not(.user)").click();
    await page.getByRole("menuitem", { name: "重新產生" }).click();
    await expect(page.locator(".versions")).toHaveText("2/2", {
      timeout: 60_000,
    });
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    const second = ((await reply(page).textContent()) ?? "").trim();
    expect(second).not.toBe("");
    await page.screenshot({ path: `${SCREENS}/msg-versions-2of2.png` });

    // ‹ shows the old answer, › comes back; the old one is not forgotten
    await page.getByRole("button", { name: "上一個版本" }).click();
    await expect(reply(page)).toHaveText(first);
    await expect(page.locator(".versions")).toHaveText("1/2");
    await page.screenshot({ path: `${SCREENS}/msg-versions-1of2.png` });
    await page.getByRole("button", { name: "下一個版本" }).click();
    await expect(reply(page)).toHaveText(second);

    // reloading reads both versions back from the events
    await page.reload();
    await expect(page.locator(".versions")).toHaveText("2/2");
  } finally {
    // nothing to stop: the model is the real one
  }
});

// FR-chat-20
test("failed_answer_has_retry", async ({ page, context }) => {
  const svc = await fakeService({ failFirst: 1 });
  try {
    await login(context);
    await makeBot(context, "操作丙", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "操作丙");
    await say(page, "會失敗");
    await expect(page.locator(".reply .err-card")).toBeVisible();
    await expect(page.getByRole("button", { name: "重試" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/msg-retry.png` });
    await page.getByRole("button", { name: "重試" }).click();
    await expect(reply(page)).toHaveText("你好，這是回答");
    await expect(page.getByRole("button", { name: "重試" })).toHaveCount(0);
    await expect(page.locator(".versions")).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("long_press_opens_the_menu_on_a_phone", async ({ page, context }) => {
  try {
    await login(context);
    const bot = await makeBot(context, "操作戊", ["husky"]);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/chat/${bot}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await say(page, "按住，請用一句話回");
    await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    const row = page.locator(".msg-row:not(.user)");
    const touch = { pointerType: "touch", clientX: 100, clientY: 200 };
    // a short touch does nothing; staying down for half a second opens it
    await row.dispatchEvent("pointerdown", touch);
    await row.dispatchEvent("pointerup", touch);
    await page.waitForTimeout(700);
    await expect(page.locator(".msg-pop")).toHaveCount(0);
    await row.dispatchEvent("pointerdown", touch);
    await expect(page.locator(".msg-pop")).toBeVisible();
    await expect(page.locator(".msg-pop").getByRole("menuitem")).toHaveText([
      "複製",
      "選取文字",
      "引用回覆",
      "複製成純文字",
      "排程這則",
      "重新產生",
      "從這裡開新對話",
    ]);
    await page.screenshot({ path: `${SCREENS}/msg-menu-mobile.png` });
  } finally {
    // nothing to stop: the model is the real one
  }
});

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-messages-data");

// FR-chat-20
test("unanswered_message_has_resend", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  let server = await startServer(DIR);
  try {
    let ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const bot = await makeBot(ctx, "操作丁", ["husky"]);
    const t = (await (
      await ctx.request.get(`/api/bots/${bot}/thread`)
    ).json()) as {
      id: number;
    };
    await ctx.close();
    await server.stop();
    // a message that was stored but never got a turn (the server went away)
    const db = new DatabaseSync(`${DIR}/anybot.db`);
    db.prepare(
      "INSERT INTO events (at_ms, bot_id, thread_id, kind, actor, body, v, client_id) VALUES (?, ?, ?, 'chat.user', 'user', ?, 1, 'seed-1')",
    ).run(Date.now(), bot, t.id, JSON.stringify({ text: "有人在嗎" }));
    db.close();
    server = await startServer(DIR);
    ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}/${t.id}`);
    await expect(page.locator(".bubble")).toHaveText("有人在嗎");
    await expect(page.locator(".noreply")).toContainText("還沒有回覆");
    await page.screenshot({ path: `${SCREENS}/msg-resend.png` });
    await page.getByRole("button", { name: "重新傳送" }).click();
    await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
    await expect(page.locator(".noreply")).toHaveCount(0);
    await ctx.close();
  } finally {
    await server.stop();
  }
});
