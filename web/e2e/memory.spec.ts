import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS, seeHow } from "./helpers";

/** The memory page, a note with its versions, 「用了 N 段記憶」 in the chat and the margin notes. */

const DIR = path.join(SCREENS, "memory");

const note = (title: string, body: string) => ({ title, body });

test("the memory page lists, filters, tidies and shows a note with its versions", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const make = async (title: string, body: string) =>
    (await (
      await context.request.post("/api/memory", { data: note(title, body) })
    ).json()) as { id: number };
  const a = await make("王小明", "A 公司負責合約，電話 0988-111-222");
  await make("王小明二", "A 公司負責合約，電話 0912-333-444");
  await make("咖啡", "喜歡手沖，不加糖");
  const put = await context.request.put(`/api/memory/${a.id}`, {
    data: { body: "A 公司負責合約，電話 0912-333-444", pinned: true },
  });
  expect(put.ok()).toBeTruthy();

  const all = (await (await context.request.get("/api/bots")).json()) as {
    bots: { id: number; kind: string }[];
  };
  const botId = all.bots.find((b) => b.kind === "bot")?.id ?? 0;
  const own = await context.request.post("/api/memory", {
    data: { title: "起步的筆記", body: "只有起步知道", bot: botId },
  });
  expect(own.ok()).toBeTruthy();

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/memory/bot/${botId}`);
  await expect(page.getByRole("heading", { name: "記憶" })).toBeVisible();
  // the Bot's own side first: only its own note
  await expect(page.locator(".ui-list-row")).toHaveCount(1);
  await expect(page.locator(".ui-list-row")).toContainText("起步的筆記");
  // the totals follow the side: one note of its own
  await expect(page.getByText(/^1 篇/)).toBeVisible();
  await page.screenshot({ path: `${DIR}/own-1440.png` });
  await page.getByText("關於你（所有 Bot 共用）").click();
  await expect(page.locator(".ui-list-row")).toHaveCount(3);
  // the totals change with the side: the 3 shared notes, not all 4
  await expect(page.getByText(/^3 篇/)).toBeVisible();
  await expect(page.getByText(/^1 篇/)).toHaveCount(0);
  await page.screenshot({ path: `${DIR}/list-1440.png` });

  // a Select filter, opened
  await page.getByRole("button", { name: "種類" }).click();
  await page.screenshot({ path: `${DIR}/filter-open-1440.png` });
  await page.getByRole("option", { name: "人" }).click();
  await expect(page.locator(".ui-list-row")).toHaveCount(0);
  await page.getByRole("button", { name: "種類" }).click();
  await page.getByRole("option", { name: "全部種類" }).click();
  await expect(page.locator(".ui-list-row")).toHaveCount(3);

  // the pinned filter, and a search
  await page.getByRole("button", { name: "顯示" }).click();
  await page.getByRole("option", { name: "釘選" }).click();
  await expect(page.locator(".ui-list-row")).toHaveCount(1);
  await page.getByRole("button", { name: "顯示" }).click();
  await page.getByRole("option", { name: "全部" }).click();
  await page.getByRole("searchbox", { name: "搜尋記憶" }).fill("咖啡");
  await expect(page.locator(".ui-list-row")).toHaveCount(1);
  await page.getByRole("searchbox", { name: "搜尋記憶" }).fill("");

  // the ⋯ menu of a row
  await page.getByRole("button", { name: "更多" }).first().click();
  await page.screenshot({ path: `${DIR}/row-menu-1440.png` });
  await page.keyboard.press("Escape");
  await page.mouse.click(4, 450);

  // tidy-up: the alike pair
  await page.getByText("整理建議（1）").click();
  await expect(page.getByText("王小明 ⇄ 王小明二")).toBeVisible();
  await page.screenshot({ path: `${DIR}/suggest-1440.png` });
  await page.getByRole("button", { name: "更多" }).first().click();
  await page.getByRole("menuitem", { name: "兩條都留著" }).click();
  await expect(page.getByText(/整理建議/)).toHaveCount(0);

  // add one by typing a sentence
  await page.getByLabel("新增一條要記得的事").fill("喜歡靠窗的座位");
  await page.getByRole("button", { name: "記住" }).click();
  await expect(page.getByText("喜歡靠窗的座位").first()).toBeVisible();
  await expect(page.locator(".ui-list-row")).toHaveCount(4);

  // the note page: text with chunks, versions with the difference
  await page.locator(`a[href="#/memory/${a.id}"]`).click();
  await expect(page).toHaveURL(new RegExp(`#/memory/${a.id}$`));
  // the list page stays mounted (hidden) behind the note: look in the note's own chunks
  await expect(
    page.locator(".mem-chunk").getByText("電話 0912-333-444").first(),
  ).toBeVisible();
  await expect(page.locator(".ui-diff .add").first()).toContainText("0912");
  await expect(page.locator(".ui-diff .del").first()).toContainText("0988");
  await page.screenshot({ path: `${DIR}/note-1440.png`, fullPage: true });

  // editing needs no save button: Esc drops the change, clicking elsewhere keeps it
  const edit = page.getByRole("button", { name: "編輯", exact: true });
  const box = page.getByLabel("內文", { exact: true });
  await edit.click();
  await box.fill("打錯了");
  await box.press("Escape");
  await expect(page.locator(".mem-chunk")).toContainText("0912-333-444");
  await edit.click();
  await box.fill("A 公司負責合約，電話 0933-555-666");
  await page.screenshot({ path: `${DIR}/note-edit-1440.png` });
  await page.getByRole("heading", { name: "設定" }).click();
  await expect(page.locator(".mem-chunk")).toContainText("0933-555-666");
  await expect(page.getByText("已儲存")).toBeVisible();

  // phone width
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: `${DIR}/note-390.png`, fullPage: true });
  await page.goto("/#/memory");
  await page.getByText("關於你（所有 Bot 共用）").click();
  await expect(page.locator(".ui-list-row").first()).toBeVisible();
  await page.screenshot({ path: `${DIR}/list-390.png` });
  await page.getByRole("button", { name: "篩選" }).click();
  await page.screenshot({ path: `${DIR}/filter-390.png` });
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(wide).toBe(false);

  // the rail has the entry
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/");
  await expect(page.getByRole("link", { name: "記憶" })).toBeVisible();
});

// FR-mem-29, FR-mem-27
test("pinned notes past what a Bot always has with it are marked and stay findable", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  const svc = await fakeService();
  await login(context);
  const bot = await makeBot(context, "釘太多", [svc]);
  for (const n of [1, 2, 3, 4, 5]) {
    const made = await context.request.post("/api/memory", {
      data: { title: `長筆記${n}`, body: "記".repeat(600), bot, pinned: true },
    });
    const { id } = (await made.json()) as { id: number };
    const pin = await context.request.put(`/api/memory/${id}`, {
      data: { pinned: true },
    });
    expect(pin.ok()).toBeTruthy();
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/memory/bot/${bot}`);
  await expect(page.locator(".ui-list-row")).toHaveCount(5);
  await expect(page.getByText("放不下", { exact: true })).toHaveCount(2);
  await expect(page.getByText(/標「放不下」的不會每次都帶/)).toBeVisible();
  await page.screenshot({ path: `${DIR}/left-out-1440.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByText("放不下", { exact: true })).toHaveCount(2);
  await page.screenshot({ path: `${DIR}/left-out-390.png` });
  // the oldest one lost its place, not its words
  const found = (await (
    await context.request.get(
      `/api/memory?bot=${bot}&q=${encodeURIComponent("長筆記1")}`,
    )
  ).json()) as { notes: { title: string }[] };
  expect(found.notes.map((x) => x.title)).toContain("長筆記1");
  await context.request.delete(`/api/bots/${bot}`);
  await svc.stop();
});

test("leaving a chat writes a margin note that can be undone, and a later message brings that memory with its reasons", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const svc = await fakeService({
    sequence: ["好的，我記下了。", "好的，我會用這些資料。"],
    tidy: '[{"op":"add","title":"座位偏好","content":"喜歡靠窗的座位","kind":"person"}]',
  });
  try {
    const bot = await makeBot(context, "記憶Bot", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await context.addInitScript(() =>
      localStorage.setItem(
        "anybot.tips.seen",
        JSON.stringify(["reply", "send"]),
      ),
    );
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("我喜歡靠窗的座位");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText("記下了");

    // another conversation: the one left is tidied into a margin note
    const threads = (await (
      await context.request.get(`/api/bots/${bot}/threads`)
    ).json()) as { threads: { id: number }[] };
    const first = threads.threads[0]?.id ?? 0;
    const second = (await (
      await context.request.post(`/api/bots/${bot}/threads`, { data: {} })
    ).json()) as { id: number };
    await context.request.put("/api/push/presence", {
      data: { thread_id: first },
    });
    await context.request.put("/api/push/presence", {
      data: { thread_id: second.id },
    });
    await expect
      .poll(
        async () =>
          (
            (await (await context.request.get("/api/memory")).json()) as {
              notes: unknown[];
            }
          ).notes.length,
        { timeout: 30_000 },
      )
      .toBeGreaterThan(0);
    // the note folds next to the answer's steps: 「記下了 1 件事」 opens it
    const margin = page.locator("[data-margin-note]");
    // the note arrives after the answer, folded under 「看過程」
    await expect(async () => {
      await seeHow(page);
      await expect(margin).toContainText("座位偏好", { timeout: 1_000 });
    }).toPass({ timeout: 30_000 });
    await expect(margin).toContainText("座位偏好", { timeout: 30_000 });
    await page.screenshot({ path: `${DIR}/chat-margin-1440.png` });
    await margin.getByRole("button", { name: "更多" }).click();
    await page.screenshot({ path: `${DIR}/chat-margin-menu-1440.png` });
    await page.keyboard.press("Escape");
    await page.mouse.click(4, 450);

    // a message in the new conversation brings the note, and says why
    await page.goto(`/#/chat/${bot}/${second.id}`);
    await page.getByLabel("訊息").fill("我的座位偏好是什麼");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText("好的");
    const used = page.locator("[data-memory-used]");
    await seeHow(page);
    await expect(used).toContainText("用了 1 段記憶");
    await used.getByText("用了 1 段記憶").click();
    await expect(used).toContainText("座位偏好");
    await expect(used).toContainText("字詞排第");
    await page.screenshot({ path: `${DIR}/chat-used-1440.png` });
    await used.getByRole("button", { name: "更多" }).click();
    await page.screenshot({ path: `${DIR}/chat-used-menu-1440.png` });
    await page.keyboard.press("Escape");
    await page.mouse.click(4, 450);

    // undo the margin note in the first conversation
    await page.goto(`/#/chat/${bot}/${first}`);
    await expect(async () => {
      await seeHow(page);
      await expect(margin).toContainText("座位偏好", { timeout: 1_000 });
    }).toPass({ timeout: 30_000 });
    await expect(margin).toContainText("座位偏好");
    await margin.getByRole("button", { name: "更多" }).click();
    await page.getByRole("menuitem", { name: "撤銷" }).click();
    await expect(margin).toContainText("已撤銷");
    const left = (await (await context.request.get("/api/memory")).json()) as {
      notes: { title: string }[];
    };
    expect(left.notes.map((n) => n.title)).not.toContain("座位偏好");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({ path: `${DIR}/chat-margin-390.png` });
  } finally {
    await svc.stop();
  }
});
