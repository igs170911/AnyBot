import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const rows = (page: Page) => rail(page).locator(".thread-row");
const reply = (page: Page) => page.locator(".reply .text");

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  // the box only sends once the thread has loaded
  await expect(page.getByRole("button", { name: "送出" })).toBeEnabled();
  await box.press("Enter");
}

async function newThread(page: Page) {
  const before = page.url();
  await rail(page).getByRole("button", { name: "新對話" }).click();
  await expect(page).not.toHaveURL(before);
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

async function menu(page: Page, row: number, item: string) {
  const r = rows(page).nth(row);
  await r.hover();
  await r.getByRole("button", { name: "對話選項" }).click();
  await page.getByRole("menuitem", { name: item }).click();
}

test("new_thread_while_other_runs", async ({ page, context }) => {
  const svc = await fakeService({ pause: 4000 });
  try {
    await login(context);
    await makeBot(context, "串甲", [svc]);
    await openChat(page, "串甲");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    const first = page.url();
    await newThread(page);
    // the first thread keeps running in the list while this one answers
    await expect(rows(page)).toHaveCount(2);
    await expect(rail(page).getByRole("img", { name: "進行中" })).toHaveCount(
      1,
    );
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await expect(page.locator(".reply .meta")).toBeVisible();
    // back in the first thread its answer completes on its own
    await page.goto(first);
    await expect(reply(page)).toHaveText("第一段收尾");
    await expect(rail(page).getByRole("img", { name: "進行中" })).toHaveCount(
      0,
    );
    // no summary model is set: the title is the first words
    await expect(rows(page).filter({ hasText: "你好" })).toHaveCount(1);
    await expect(rows(page).filter({ hasText: "慢慢說" })).toHaveCount(1);
  } finally {
    await svc.stop();
  }
});

test("search_jumps_to_message", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "串乙", [svc]);
    await openChat(page, "串乙");
    await say(page, "今天的天氣真好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    const first = page.url();
    await newThread(page);
    await say(page, "完全不同的話題");
    await expect(reply(page)).toHaveText("你好，這是回答");
    // two characters, in another thread
    await rail(page).getByRole("button", { name: "搜尋", exact: true }).click();
    await page.getByLabel("搜尋對話").fill("天氣");
    const all = page
      .getByRole("list", { name: "搜尋結果" })
      .getByRole("button");
    // the thread's name (the first words) matches too, listed first
    await expect(all).toHaveCount(2);
    await expect(all.first()).toContainText("對話名字相符");
    const hit = all.filter({ hasNotText: "對話名字相符" });
    await expect(hit).toHaveCount(1);
    await expect(hit).toContainText("今天的天氣真好");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.screenshot({ path: `${SCREENS}/search.png` });
    await hit.click();
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+\/\d+$/);
    expect(page.url().split("/").slice(0, -1).join("/")).toBe(first);
    await expect(page.locator(".msg-row.marked")).toContainText(
      "今天的天氣真好",
    );
    await expect(page.getByLabel("搜尋對話")).toHaveCount(0);
    await rail(page).getByRole("button", { name: "搜尋", exact: true }).click();
    await expect(page.getByLabel("搜尋對話")).toHaveValue("");
    await page.getByLabel("搜尋對話").fill("沒有這句話");
    await expect(page.getByText("沒有找到")).toBeVisible();
  } finally {
    await svc.stop();
  }
});

test("archive_and_restore", async ({ page, context }) => {
  const svc = await fakeService({ pause: 5000 });
  try {
    await login(context);
    await makeBot(context, "串丙", [svc]);
    await openChat(page, "串丙");
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await newThread(page);
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await expect(rows(page)).toHaveCount(2);
    // a running thread cannot be archived
    const busy = rows(page).first();
    await busy.hover();
    await busy.getByRole("button", { name: "對話選項" }).click();
    await expect(page.getByRole("menuitem", { name: "封存" })).toBeDisabled();
    await expect(page.getByText("進行中的對話不能封存")).toBeVisible();
    await page.keyboard.press("Escape");
    await page.getByLabel("訊息").click();
    // an idle one can
    await rail(page).getByRole("button", { name: "已封存" }).click();
    await expect(rows(page)).toHaveCount(0);
    await rail(page).getByRole("button", { name: "返回對話" }).click();
    await menu(page, 1, "封存");
    await expect(rows(page)).toHaveCount(1);
    await rail(page).getByRole("button", { name: "已封存" }).click();
    await expect(rows(page)).toHaveCount(1);
    await rows(page).first().hover();
    await rows(page).first().getByRole("button", { name: "還原" }).click();
    await expect(rows(page)).toHaveCount(0);
    await rail(page).getByRole("button", { name: "返回對話" }).click();
    await expect(rows(page)).toHaveCount(2);
  } finally {
    await svc.stop();
  }
});

test("rename_and_delete", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "串丁", [svc]);
    await openChat(page, "串丁");
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await newThread(page);
    await expect(rows(page)).toHaveCount(2);
    await menu(page, 1, "改名");
    const edit = page.getByLabel("對話名稱");
    await edit.fill("我的專案");
    await edit.press("Enter");
    await expect(rows(page).nth(1)).toContainText("我的專案");
    await menu(page, 1, "刪除");
    await page
      .getByRole("dialog", { name: "刪除對話" })
      .getByRole("button", { name: "刪除" })
      .click();
    await expect(rows(page)).toHaveCount(1);
  } finally {
    await svc.stop();
  }
});

test("fork_from_message", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "串戊", [svc]);
    await openChat(page, "串戊");
    await say(page, "第一個問題");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await say(page, "第二個問題");
    await expect(reply(page)).toHaveCount(2);
    const source = page.url();
    // fork at the first answer
    const row = page.locator(".msg-row").nth(1);
    await row.hover();
    await row.getByRole("button", { name: "更多選項" }).click();
    await page.getByRole("menuitem", { name: "從這裡開新對話" }).click();
    await expect(page).not.toHaveURL(source);
    await expect(page.locator(".inherited")).toContainText("第一個問題");
    await expect(page.locator(".inherited")).toContainText("你好，這是回答");
    await expect(page.locator(".inherited")).not.toContainText("第二個問題");
    await expect(page.locator(".fork-note")).toContainText("開的新對話");
    const own = page.locator(".chat-col > .msg-row .reply .text");
    await say(page, "新的問題");
    await expect(page.locator(".msg-row.user .bubble").last()).toHaveText(
      "新的問題",
    );
    await expect(own).toHaveText("你好，這是回答");
    expect(svc.asked.at(-1)).toContain("新的問題");
    // the source thread still has both of its questions
    await page.goto(source);
    await expect(page.locator(".bubble")).toHaveCount(2);
  } finally {
    await svc.stop();
  }
});

test("unread_dot", async ({ page, context }) => {
  const svc = await fakeService({ pause: 2500 });
  try {
    await login(context);
    await makeBot(context, "串己", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "串己");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await newThread(page);
    const dot = rail(page).getByRole("img", { name: "有新回覆" });
    await expect(dot).toHaveCount(0);
    // the other thread finishes while this one is open
    await expect(dot).toHaveCount(1, { timeout: 10_000 });
    await expect(rail(page).getByRole("img", { name: "進行中" })).toHaveCount(
      0,
    );
    await page.screenshot({ path: `${SCREENS}/threads.png` });
    // reading it clears the dot
    await rows(page)
      .filter({
        has: page.getByRole("img", { name: "有新回覆" }),
      })
      .getByRole("link")
      .click();
    await expect(reply(page)).toHaveText("第一段收尾");
    await expect(dot).toHaveCount(0);
    await page.reload();
    await expect(reply(page)).toHaveText("第一段收尾");
    await expect(dot).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("rail_with_many_bots_keeps_threads_visible", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await page.setViewportSize({ width: 1440, height: 900 });
    const active = await makeBot(context, "活躍", [svc]);
    // the very first Bot of a fresh server starts pinned; this one should not be
    await context.request.put(`/api/bots/${active}`, {
      data: { pinned: false },
    });
    for (let i = 1; i <= 12; i++) {
      const r = await context.request.post("/api/bots", {
        data: { name: `夥伴${String(i).padStart(2, "0")}` },
      });
      const { id } = (await r.json()) as { id: number };
      if (i <= 5)
        await context.request.put(`/api/bots/${id}`, {
          data: { pinned: true },
        });
    }
    await openChat(page, "活躍");
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await newThread(page);
    await say(page, "第二題");
    await expect(reply(page)).toHaveText("你好，這是回答");
    const r = rail(page);
    // only pinned Bots are in the grid; the others are one-line rows
    const grid = r.locator(".pinned-grid");
    await expect(grid.getByRole("link", { name: "夥伴03" })).toBeVisible();
    await expect(grid.getByRole("link", { name: "夥伴09" })).toHaveCount(0);
    const list = r.locator(".rail-groups");
    await expect(list.getByRole("link", { name: "夥伴09" })).toBeVisible();
    await expect(list.getByRole("link", { name: "活躍" })).toContainText(
      "你好，這是回答",
    );
    // the open Bot's conversations stay on screen
    await expect(r.locator(".threads")).toBeInViewport({ ratio: 1 });
    await expect(rows(page).first()).toBeInViewport({ ratio: 1 });
    // header: only the thread title and its menu
    const top = page.locator(".top");
    await expect(top.locator(".title")).toHaveText("第二題");
    await expect(top.locator(".bot-name")).toHaveCount(0);
    // pin from the row menu, unpin from the grid cell menu
    await list.locator(".bot-row", { hasText: "夥伴09" }).hover();
    await r.getByRole("button", { name: "夥伴09 選項" }).click();
    await r.getByRole("menuitem", { name: "釘選", exact: true }).click();
    await expect(grid.getByRole("link", { name: "夥伴09" })).toBeVisible();
    await grid.locator("li", { hasText: "夥伴09" }).hover();
    await r.getByRole("button", { name: "夥伴09 選項" }).click();
    await r.getByRole("menuitem", { name: "取消釘選" }).click();
    await expect(grid.getByRole("link", { name: "夥伴09" })).toHaveCount(0);
    // collapsing is remembered
    await r.getByRole("button", { name: /^Bot/ }).click();
    await expect(list.getByRole("link")).toHaveCount(0);
    await page.reload();
    await expect(r.locator(".group-head").first()).toBeVisible();
    await expect(list.getByRole("link")).toHaveCount(0);
    await r.getByRole("button", { name: /^Bot/ }).click();
    await expect(list.getByRole("link", { name: "夥伴09" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/threads.png` });
  } finally {
    await svc.stop();
  }
});
