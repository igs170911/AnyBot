import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, SCREENS, seeHow, seeHowUntil } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** Rules about text (09-2, M4): the answer is kept in Traditional Chinese, and the rules page. */

// real husky answers can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await page
    .getByRole("navigation", { name: "側邊欄" })
    .getByRole("link", { name })
    .click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

const SIMPLIFIED = "这是软件的说明。\n```\n这是代码\n```\n好了";

// FR-rule-6, FR-rule-11, FR-rule-12
test("an answer in simplified is shown and kept in traditional, code stays, the original can be shown", async ({
  page,
  context,
}) => {
  try {
    await login(context);
    await makeBot(context, "規則甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "規則甲");
    await say(
      page,
      `請逐字照抄下面的內容，不要改任何字，也不要加別的：\n${SIMPLIFIED}`,
    );
    const text = page.locator(".reply .text").first();
    await expect(text).toContainText("這是軟體的說明", { timeout: 60_000 });
    await expect(text).not.toContainText("这是软件");
    // the code block is not changed
    await expect(text.locator("pre")).toContainText("这是代码");
    await page.locator(".mood").getByText("完成").waitFor();
    // what the model said is two clicks away: 看過程, then 顯示原文
    await seeHow(page);
    await page.getByRole("button", { name: "顯示原文" }).click();
    await expect(page.locator(".reply-original")).toContainText(
      "这是软件的说明",
    );
    await page.screenshot({ path: `${SCREENS}/rules-original-1440.png` });
    // what is kept is the fixed text
    await page.reload();
    await expect(page.locator(".reply .text").first()).toContainText(
      "這是軟體的說明",
    );
    await seeHow(page);
    await expect(page.getByRole("button", { name: "顯示原文" })).toBeVisible();
    // the list, the search and the preview see the fixed text, not the original
    await expect
      .poll(
        async () => {
          const bots = (await (
            await context.request.get("/api/bots")
          ).json()) as { bots: { name: string; last_line?: string }[] };
          return bots.bots.find((x) => x.name === "規則甲")?.last_line ?? "";
        },
        { timeout: 30_000 },
      )
      .toContain("這是軟體的說明");
    await expect(
      page.locator("aside, nav").getByText("這是軟體的說明").first(),
    ).toBeVisible();
    // the user asks for simplified: nothing is changed
    // asked as a copy: the system prompt says Traditional, so a plain 「write
    // simplified」 sometimes gets a polite refusal from the real model
    await say(
      page,
      "我要簡體字的版本：請逐字照抄下面這句，不要改任何字，也不要加別的：\n这是软件的说明",
    );
    await expect(page.locator(".reply .text").nth(1)).toContainText(
      /[这软说们为]/,
      { timeout: 60_000 },
    );
    await seeHow(page);
    await expect(page.getByRole("button", { name: "顯示原文" })).toHaveCount(1);
  } finally {
    // the model is the real husky: nothing to stop
  }
});

// FR-rule-10
test("the rules page filters by moment, shows candidates, hits and versions, and tries a text", async ({
  page,
  context,
}) => {
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "規則乙" },
  });
  const bot = ((await r.json()) as { id: number }).id;
  const add = (data: object) =>
    context.request.post(`/api/gate/rules?bot=${bot}`, {
      data: { category: "text", result: "allow", phase: "reply", ...data },
    });
  await add({
    action: "contains",
    target: "foo",
    how: "flag",
    status: "candidate",
    cases: ["a foo", "b foo", "c foo"],
  });
  const made = await add({
    action: "emoji",
    target: "*",
    how: "fix",
    note: "不用 emoji",
    cases: ["好 😀"],
  });
  const id = ((await made.json()) as { id: number }).id;
  await context.request.put(`/api/gate/rules/${id}`, {
    data: {
      category: "text",
      action: "emoji",
      target: "*",
      result: "allow",
      phase: "reply",
      how: "flag",
      note: "不用 emoji",
      cases: ["好 😀"],
    },
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/manage/bot/${bot}/rules`);
  const list = page.getByRole("region", { name: "規則清單" });
  await expect(list.getByText("回答一律轉成繁體")).toBeVisible();
  await expect(list.getByText("第 2 版")).toBeVisible();
  await list.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/rules-page-1440.png` });
  const filter = page.locator(".gate-filter");
  await filter.getByRole("button", { name: "時機" }).click();
  await page.getByRole("option", { name: "候選" }).click();
  await expect(list.getByText("含「foo」")).toBeVisible();
  await expect(list.getByText("還沒生效：3 個案例")).toBeVisible();
  await expect(list.getByText("回答一律轉成繁體")).toHaveCount(0);
  await list.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/rules-candidates-1440.png` });
  await filter.getByRole("button", { name: "時機" }).click();
  await page.getByRole("option", { name: "動手前" }).click();
  await expect(list.getByText("含「foo」")).toHaveCount(0);
  // try a text
  await page.getByLabel("貼一段文字，看規則會怎麼處理").fill("这是软件");
  await page.getByRole("button", { name: "試跑" }).click();
  await expect(page.locator(".gate-try-text")).toHaveText("這是軟體");
  await page.setViewportSize({ width: 390, height: 844 });
  await list.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/rules-page-390.png` });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await list.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/rules-page-dark.png` });
});

// FR-rule-8, FR-rule-9
test("a Bot proposes a rule: the card asks, yes makes it active", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return {
        call: [
          {
            name: "propose_rule",
            args: {
              when: "emoji",
              value: "*",
              do: "fix",
              why: "你說過不要 emoji",
              example: "好的 😀",
            },
          },
        ],
        say: "我提議一條規則。",
      };
    return { say: "提議好了。" };
  });
  await login(context);
  const bot = await loopBot(context, "提議甲", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "以後別用 emoji");
  const card = page.getByRole("region", { name: /提議規則/ });
  await expect(card).toContainText("有 emoji");
  await expect(card).toContainText("你說過不要 emoji");
  await expect(card).toContainText("好的 😀");
  await page.screenshot({ path: `${SCREENS}/rules-propose-1440.png` });
  await card.getByRole("button", { name: "好" }).click();
  await expect(card).toContainText("已加入規則");
  const rules = (await (
    await context.request.get(`/api/gate/rules?bot=${bot}`)
  ).json()) as { rules: { action: string; status: string }[] };
  expect(rules.rules.find((r) => r.action === "emoji")?.status).toBe("active");
  await page.screenshot({ path: `${SCREENS}/rules-propose-accepted-1440.png` });
});

// FR-rule-18
test("an answer after a change nobody checked is marked", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const dir = path.resolve(import.meta.dirname, "../../target/e2e-work-rules");
  mkdirSync(dir, { recursive: true });
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return {
        call: [
          {
            name: "edit_file",
            args: { path: "a.txt", old_text: "", new_text: "hello\n" },
          },
        ],
      };
    return { say: "改好了。" };
  });
  await login(context);
  const bot = await loopBot(context, "驗證甲", svc, {
    "bot.tools.files": true,
    "bot.work_dir": dir,
    "bot.permission_mode": "allow_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "寫個檔");
  await expect(page.locator(".reply .text").last()).toContainText("改好了");
  await seeHowUntil(
    page,
    page.locator(".reply .note", { hasText: "這一輪沒有驗證" }).last(),
  );
  await page.screenshot({ path: `${SCREENS}/rules-unverified-1440.png` });
});
