import { expect, type Page, test } from "@playwright/test";
import {
  answers,
  fakeService,
  login,
  makeBot,
  openSwitcher,
  SCREENS,
  switcher,
} from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const rows = (page: Page) => switcher(page).locator(".thread-row");
const answered = async (page: Page) => {
  await expect(reply(page)).not.toHaveText("", { timeout: 60_000 });
  await expect(
    page.getByRole("button", { name: "停止", exact: true }),
  ).toHaveCount(0, {
    timeout: 60_000,
  });
};

const reply = (page: Page) => answers(page);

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
  const box = await openSwitcher(page);
  await box.getByRole("button", { name: "新對話" }).click();
  await expect(page).not.toHaveURL(before);
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
  // the list closes by itself a moment after the address changes
  await expect(switcher(page)).toHaveCount(0);
}

async function menu(page: Page, row: number, item: string) {
  await openSwitcher(page);
  const r = rows(page).nth(row);
  await r.hover();
  await r.getByRole("button", { name: "對話選項" }).click();
  await page.getByRole("menuitem", { name: item }).click();
}

/** Bots a test made for itself; removed after it so later specs see a short rail. */
const made: number[] = [];
test.afterEach(async ({ context }) => {
  for (const id of made.splice(0))
    await context.request.delete(`/api/bots/${id}`);
});

// FR-thr-9
test("new_thread_while_other_runs", async ({ page, context }) => {
  const svc = await fakeService({ hold: true });
  try {
    await login(context);
    await makeBot(context, "串甲", [svc]);
    await openChat(page, "串甲");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    const first = page.url();
    await newThread(page);
    // the first thread keeps running in the list while this one answers
    await openSwitcher(page);
    await expect(rows(page)).toHaveCount(2);
    await expect(
      switcher(page).getByRole("img", { name: "進行中" }),
    ).toHaveCount(1);
    await page.keyboard.press("Escape");
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await expect(page.locator(".msg-row .hov")).toBeVisible();
    // back in the first thread its answer completes on its own
    svc.release();
    await page.goto(first);
    await expect(reply(page)).toHaveText("第一段收尾");
    await openSwitcher(page);
    await expect(
      switcher(page).getByRole("img", { name: "進行中" }),
    ).toHaveCount(0);
    // no summary model is set: the Bot's own model names both threads
    await expect(rows(page).filter({ hasText: "測試標題" })).toHaveCount(2);
  } finally {
    await svc.stop();
  }
});

// FR-thr-8
test("search_jumps_to_message", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "串乙", ["husky"]);
    await openChat(page, "串乙");
    const untitled = await page.title();
    await say(page, "今天的天氣真好，請用一句話回我");
    await answered(page);
    // wait for the automatic title, so the search results do not shuffle later
    await expect
      .poll(() => page.title(), { timeout: 60_000 })
      .not.toBe(untitled);
    const titled = await page.title();
    const first = page.url();
    await newThread(page);
    await say(page, "完全不同的話題，請用一句話回我");
    await answered(page);
    await expect.poll(() => page.title(), { timeout: 60_000 }).not.toBe(titled);
    // two characters, in another thread
    await rail(page).getByRole("button", { name: "搜尋", exact: true }).click();
    await page.getByLabel("搜尋對話").fill("天氣");
    const all = page
      .getByRole("list", { name: "搜尋結果" })
      .getByRole("button");
    // the model's own answer may repeat the word, and the thread's title
    // (shown on every hit of the thread, and as a title hit) may hold my
    // words too: pick the hit whose snippet is my message
    const hit = all
      .filter({
        has: page.locator(".hit-text", { hasText: "今天的天氣真好" }),
      })
      .first();
    await expect(hit).toBeVisible();
    await expect(hit).toContainText("今天的天氣真好");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.screenshot({ path: `${SCREENS}/search.png` });
    // let the result list settle (title and message hits arrive separately)
    await page.waitForTimeout(800);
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
    // the thread's name matches too, listed with the note
    const named = (await page.title()).split(" · ")[0] ?? "";
    await page.getByLabel("搜尋對話").fill(named);
    await expect(all.first()).toContainText("對話名字相符");
  } finally {
  }
});

// FR-thr-13
test("archive_and_restore", async ({ page, context }) => {
  const svc = await fakeService({ hold: true });
  try {
    await login(context);
    await makeBot(context, "串丙", [svc]);
    await openChat(page, "串丙");
    await say(page, "你好");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await newThread(page);
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await openSwitcher(page);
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
    await openSwitcher(page);
    await switcher(page).getByRole("button", { name: "已封存" }).click();
    await expect(rows(page)).toHaveCount(0);
    await switcher(page).getByRole("button", { name: "返回對話" }).click();
    await menu(page, 1, "封存");
    await expect(rows(page)).toHaveCount(1);
    await switcher(page).getByRole("button", { name: "已封存" }).click();
    await expect(rows(page)).toHaveCount(1);
    await rows(page).first().hover();
    await rows(page).first().getByRole("button", { name: "還原" }).click();
    await expect(rows(page)).toHaveCount(0);
    await switcher(page).getByRole("button", { name: "返回對話" }).click();
    await expect(rows(page)).toHaveCount(2);
  } finally {
    await svc.stop();
  }
});

// FR-thr-14
test("rename_and_delete", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "串丁", ["husky"]);
    await openChat(page, "串丁");
    await say(page, "你好");
    await answered(page);
    await newThread(page);
    await openSwitcher(page);
    await expect(rows(page)).toHaveCount(2);
    await menu(page, 1, "改名");
    const edit = page.getByLabel("對話名稱");
    await edit.fill("我的專案");
    await edit.press("Enter");
    await expect(rows(page).nth(1)).toContainText("我的專案");
    await menu(page, 1, "刪除");
    await expect(rows(page)).toHaveCount(1);
    await page.getByRole("button", { name: "復原" }).click();
    await expect(rows(page)).toHaveCount(2);
  } finally {
  }
});

// FR-thr-12
test("fork_from_message", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "串戊", ["husky"]);
    await openChat(page, "串戊");
    await say(page, "第一個問題");
    await answered(page);
    const firstAnswer = ((await reply(page).textContent()) ?? "")
      .trim()
      .slice(0, 8);
    await say(page, "第二個問題");
    await expect(reply(page)).toHaveCount(2, { timeout: 60_000 });
    const source = page.url();
    // fork at the first answer
    const row = page.locator(".msg-row").nth(1);
    await row.hover();
    await row.getByRole("button", { name: "更多選項" }).click();
    await page.getByRole("menuitem", { name: "從這裡開新對話" }).click();
    await expect(page).not.toHaveURL(source);
    await expect(page.locator(".inherited")).toContainText("第一個問題");
    await expect(page.locator(".inherited")).toContainText(firstAnswer);
    await expect(page.locator(".inherited")).not.toContainText("第二個問題");
    await expect(page.locator(".fork-note")).toContainText("開的新對話");
    const own = page.locator(".chat-col > .msg-row .reply .text");
    await say(page, "新的問題");
    await expect(page.locator(".msg-row.user .bubble").last()).toHaveText(
      "新的問題",
    );
    await expect(own).not.toHaveText("", { timeout: 60_000 });
    // the source thread still has both of its questions
    await page.goto(source);
    await expect(page.locator(".bubble")).toHaveCount(2);
  } finally {
  }
});

// FR-thr-6
test("unread_dot", async ({ page, context }) => {
  const svc = await fakeService({ hold: true });
  try {
    await login(context);
    await makeBot(context, "串己", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "串己");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await newThread(page);
    await openSwitcher(page);
    const dot = switcher(page).getByRole("img", { name: "有新回覆" });
    await expect(dot).toHaveCount(0);
    // the other thread finishes while this one is open
    svc.release();
    await expect(dot).toHaveCount(1, { timeout: 15_000 });
    await expect(
      switcher(page).getByRole("img", { name: "進行中" }),
    ).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/threads.png` });
    // reading it clears the dot
    await rows(page)
      .filter({
        has: page.getByRole("img", { name: "有新回覆" }),
      })
      .getByRole("link")
      .click();
    await expect(reply(page)).toHaveText("第一段收尾");
    await openSwitcher(page);
    await expect(dot).toHaveCount(0);
    await page.reload();
    await expect(reply(page)).toHaveText("第一段收尾");
    await openSwitcher(page);
    await expect(dot).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("rail_with_many_bots_shows_only_bots", async ({ page, context }) => {
  try {
    await login(context);
    await page.setViewportSize({ width: 1440, height: 900 });
    const active = await makeBot(context, "活躍", ["husky"]);
    made.push(active);
    // the very first Bot of a fresh server starts pinned; this one should not be
    await context.request.put(`/api/bots/${active}`, {
      data: { pinned: false },
    });
    for (let i = 1; i <= 12; i++) {
      const r = await context.request.post("/api/bots", {
        data: { name: `夥伴${String(i).padStart(2, "0")}` },
      });
      const { id } = (await r.json()) as { id: number };
      made.push(id);
      if (i <= 5)
        await context.request.put(`/api/bots/${id}`, {
          data: { pinned: true },
        });
    }
    await openChat(page, "活躍");
    await say(page, "請用一句話回答：一加一等於多少？");
    await answered(page);
    await newThread(page);
    await say(page, "請用一句話回答：二加二等於多少？");
    await answered(page);
    const r = rail(page);
    // only pinned Bots are in the grid; the others are one-line rows
    const grid = r.locator(".pinned-grid");
    await expect(grid.getByRole("link", { name: "夥伴03" })).toBeVisible();
    await expect(grid.getByRole("link", { name: "夥伴09" })).toHaveCount(0);
    const list = r.locator(".rail-groups");
    await expect(list.getByRole("link", { name: "夥伴09" })).toBeVisible();
    // (the open Bot shows no preview line; the other Bots with answers do)
    await expect(list.getByRole("link", { name: "活躍" })).toBeVisible();
    // the rail has only Bots: the conversations moved to the header title
    await expect(r.locator(".threads, .thread-row")).toHaveCount(0);
    await expect(r.getByRole("button", { name: "新對話" })).toHaveCount(0);
    const top = page.locator(".top");
    await expect(top.locator(".bot-pill-name")).toHaveText("活躍");
    await expect(page).toHaveTitle(/^.+ · 活躍$/);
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
  }
});
