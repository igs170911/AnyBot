import { expect, type Locator, type Page, test } from "@playwright/test";
import { dismiss, expand, filesDrawerCases, menu } from "./expandHelpers";
import { securityCases } from "./expandSecurity";
import { skillsCases } from "./expandSkills";
import { designPopoverCases, liveCases, wideDrawerCases } from "./expandUi";
import { fakeService, login, makeBot, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** 全部展開: every popover, menu, picker and dialog stays in the window and leaves its opener uncovered. */

/** Bots a test made for itself; removed after it so later specs see a short rail. */
const made: number[] = [];
test.afterEach(async ({ context }) => {
  for (const id of made.splice(0))
    await context.request.delete(`/api/bots/${id}`);
});

async function seed(context: Parameters<typeof login>[0], tag: string) {
  const svc = await fakeService({ pause: 6000, rich: "**粗** 文字" });
  await login(context);
  const main = await makeBot(context, `主角${tag}`, [svc]);
  made.push(main);
  await context.request.put(`/api/bots/${main}`, { data: { pinned: true } });
  for (let i = 1; i <= 14; i++) {
    const r = await context.request.post("/api/bots", {
      data: { name: `夥伴${tag}${String(i).padStart(2, "0")}` },
    });
    const { id } = (await r.json()) as { id: number };
    made.push(id);
    if (i <= 3)
      await context.request.put(`/api/bots/${id}`, { data: { pinned: true } });
  }
  await context.request.post("/api/groups", { data: { name: `工作${tag}` } });
  return { svc, main };
}

async function chatCases(page: Page, tag: string) {
  const say = async (t: string, key = "Enter") => {
    await page.getByLabel("訊息").fill(t);
    await page.getByLabel("訊息").press(key);
  };
  await say("請排版");
  await expect(page.locator(".reply .text")).toContainText("粗");
  const title = page.locator(".top .ts-btn");

  // the title switcher: popover on a desktop, bottom sheet on a phone
  await title.click();
  const sw = page.getByRole("dialog", { name: "切換對話" });
  await expand(page, `${tag}-switcher`, sw, title);
  const row = sw.locator(".thread-row").first();
  await row.hover();
  const more = row.getByRole("button", { name: "對話選項" });
  await more.click();
  await expand(
    page,
    `${tag}-switcher-row-menu`,
    page.locator(".thread-pop"),
    more,
  );
  await page.keyboard.press("Escape");
  await sw.getByRole("button", { name: "已封存" }).click();
  await expand(page, `${tag}-switcher-archived`, sw, title);
  await sw.getByRole("button", { name: "返回對話" }).click();
  await dismiss(page, sw);

  // the header's own ⋯ menu and the delete dialog it leads to
  const head = page.locator(".top").getByRole("button", { name: "對話選項" });
  await head.click();
  await expand(page, `${tag}-thread-menu`, menu(page), head);
  await page.getByRole("menuitem", { name: "這段對話的檔案" }).click();
  await filesDrawerCases(page, tag);
  await liveCases(page, tag, head);
  await head.click();
  await page.getByRole("menuitem", { name: "刪除" }).click();
  const del = page.getByRole("dialog", { name: "對話", exact: true });
  await expand(page, `${tag}-delete-dialog`, del);
  await del.getByRole("button", { name: "取消" }).click();

  // a message's ⋯ menu and the reaction picker
  await page.locator(".reply .text").hover();
  const msgMore = page.locator(".msg-row:not(.user) .msg-more").first();
  await msgMore.click();
  await expand(page, `${tag}-message-menu`, page.locator(".msg-pop"), msgMore);
  await page.mouse.click(4, 450);
  await page.locator(".reply .text").hover();
  const smile = page
    .locator(".hov")
    .getByRole("button", { name: "新增表情回應" });
  await smile.click();
  await expand(
    page,
    `${tag}-reaction-picker`,
    page.getByRole("dialog", { name: "新增表情回應" }),
    smile,
  );
  await smile.click();

  // the @ list of the Bots this one can ask
  const input = page.getByLabel("訊息");
  await input.fill("@夥");
  await expand(
    page,
    `${tag}-ask-list`,
    page.getByRole("list", { name: "可以找的 Bot" }),
    input,
  );
  await input.fill("");
  // the send arrow's menu, with a queued line above the box
  await say("慢慢說");
  await expect(page.locator(".reply .text").last()).toHaveText("第一段");
  await say("排隊的話", "Control+Enter"); // waits; plain Enter cuts in
  await expect(page.locator("p.queued")).toBeVisible();
  await page.getByLabel("訊息").fill("馬上改");
  const arrow = page.getByRole("button", { name: "更多送法" });
  await arrow.click();
  await expand(page, `${tag}-send-menu`, menu(page), arrow, [
    page.locator("p.queued"),
  ]);
  await dismiss(page, menu(page));
  await drawerCases(page, tag);
}

/** The Bot settings slide-out: flush to the right edge on a desktop, the whole window on a phone. */
async function drawerCases(page: Page, tag: string) {
  const opener = page.getByRole("button", { name: "Bot 設定", exact: true });
  await opener.click();
  const drawer = page.getByRole("dialog", { name: "Bot 設定" });
  await expect(drawer).toBeVisible();
  await page.waitForTimeout(300);
  const box = await drawer.boundingBox();
  const view = page.viewportSize();
  if (!box || !view) throw new Error("drawer: nothing to measure");
  expect(box.x, "drawer left").toBeGreaterThanOrEqual(0);
  expect(box.y, "drawer top").toBeGreaterThanOrEqual(0);
  expect(box.x + box.width, "drawer right").toBeLessThanOrEqual(view.width);
  expect(box.y + box.height, "drawer bottom").toBeLessThanOrEqual(view.height);
  await page.screenshot({ path: `${SCREENS}/expand-${tag}-bot-drawer.png` });
  // its model list opens inside the window, off the button
  const model = drawer.getByRole("button", { name: "主要模型" });
  await model.click();
  await expand(
    page,
    `${tag}-drawer-model-picker`,
    page.getByRole("listbox"),
    model,
  );
  await page.keyboard.press("Escape");
  await expect(drawer).toBeVisible();
  await drawer.getByRole("button", { name: "關閉", exact: true }).click();
  await expect(drawer).toHaveCount(0);
}

/** The 新增 dialog, from wherever its opener is. */
async function newDialogCases(page: Page, tag: string, opener: Locator) {
  const dlg = page.getByRole("dialog", { name: "新增" });
  await expect(dlg).toBeVisible();
  await expand(page, `${tag}-new-dialog`, dlg);
  await dlg.getByRole("tab", { name: "群組聊天" }).click();
  await expand(page, `${tag}-new-dialog-group`, dlg);
  await dlg.getByRole("button", { name: "取消" }).click();
  await expect(dlg).toHaveCount(0);
  expect(await opener.isVisible()).toBe(true);
}

/** The phone's home: the 你 menu, and the new button's dialog. */
async function phoneHomeCases(page: Page, tag: string) {
  await page.goto("/#/");
  await expect(page.getByRole("heading", { name: "AnyBot" })).toBeVisible();
  const you = page.getByRole("button", { name: "你", exact: true });
  await you.click();
  await expand(page, `${tag}-phone-you-menu`, menu(page), you);
  await dismiss(page, menu(page));
  const add = page.getByRole("button", { name: "新增", exact: true });
  await add.click();
  await newDialogCases(page, `${tag}-phone`, add);
}

async function railCases(page: Page, tag: string) {
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  const add = rail.getByRole("button", { name: "新增" });
  await add.click();
  await expand(page, `${tag}-rail-add`, menu(page), add);
  await page.getByRole("menuitem", { name: "新增 Bot" }).click();
  await newDialogCases(page, tag, add);

  const search = rail.getByRole("button", { name: "搜尋", exact: true });
  await search.click();
  await page.getByLabel("搜尋對話").fill("排");
  const panel = page.locator(".search-panel");
  await expect(panel.getByRole("list", { name: "搜尋結果" })).toBeVisible();
  await expand(page, `${tag}-rail-search`, panel, search);
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);

  const row = rail.locator(".bot-row").first();
  await row.hover();
  const botMore = rail.getByRole("button", { name: /夥伴\S+ 選項/ }).last();
  await botMore.scrollIntoViewIfNeeded();
  await botMore.click();
  await expand(page, `${tag}-rail-bot-menu`, menu(page), botMore);
  // 移至 opens its sections inside the same menu, which must still fit
  await page.getByRole("menuitem", { name: "移至", exact: true }).click();
  await expand(page, `${tag}-rail-bot-menu-move`, menu(page).first(), botMore);
  await dismiss(page, menu(page));

  const cell = rail.locator(".pinned-grid li").first();
  await cell.hover();
  const cellMore = cell.getByRole("button", { name: /選項/ });
  await cellMore.click();
  await expand(page, `${tag}-rail-pinned-menu`, menu(page), cellMore);
  await dismiss(page, menu(page));

  const you = rail.getByRole("button", { name: "你", exact: true });
  await you.click();
  await expand(page, `${tag}-you-menu`, menu(page), you);
  await dismiss(page, menu(page));
}

/** The face editor fills the window; its share popover stays inside and off its button. */
async function faceCases(page: Page, tag: string) {
  await page.getByRole("button", { name: "捏臉" }).click();
  const editor = page.getByRole("dialog", { name: "捏臉" });
  await expect(editor).toBeVisible();
  const share = editor.getByRole("button", { name: "分享與我的風格" });
  await share.click();
  await expand(
    page,
    `${tag}-face-share`,
    page.getByRole("dialog", { name: "分享與我的風格" }),
    share,
  );
  await page.keyboard.press("Escape");
  const sideways = await editor.evaluate((e) => e.scrollWidth - e.clientWidth);
  expect(sideways, "the editor does not scroll sideways").toBeLessThanOrEqual(
    0,
  );
  const box = await editor.boundingBox();
  expect(box?.width).toBe(page.viewportSize()?.width);
  await editor.getByRole("button", { name: "關閉" }).click();
  await expect(editor).toBeHidden();
}

async function manageCases(page: Page, tag: string, mainId: number) {
  await page.goto("/#/manage/bot");
  const add = page.getByRole("button", { name: "新 Bot" });
  await expand(page, `${tag}-manage-new-bot-button`, add);
  await add.click();
  const dlg = page.getByRole("dialog", { name: "新 Bot" });
  await expand(page, `${tag}-new-bot-dialog`, dlg);
  await page.keyboard.press("Escape");
  if (await dlg.isVisible())
    await dlg
      .getByRole("button", { name: /取消|關閉/ })
      .first()
      .click();

  await page.goto(`/#/manage/bot/${mainId}`);
  await faceCases(page, tag);
  const model = page.getByRole("button", { name: "主要模型" });
  await model.click();
  await expand(page, `${tag}-model-picker`, page.getByRole("listbox"), model);
  await page.keyboard.press("Escape");
  const headMore = page
    .getByRole("button", { name: "更多", exact: true })
    .first();
  await headMore.click();
  await expand(page, `${tag}-bot-more-menu`, menu(page), headMore);

  await page.goto("/#/manage/models");
  const addService = page.getByRole("button", { name: "加服務" });
  await addService.click();
  await expand(
    page,
    `${tag}-add-service-dialog`,
    page.getByRole("dialog", { name: "加服務" }),
  );
}

for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_everything_${tag}`, async ({ page, context }) => {
    test.setTimeout(120_000);
    const phone = tag === "phone";
    const { svc, main } = await seed(context, tag);
    try {
      await page.setViewportSize(size);
      await page.goto(`/#/chat/${main}`);
      await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
      await chatCases(page, tag);
      // a phone has no rail: its home is the Bot list
      if (phone) await phoneHomeCases(page, tag);
      else await railCases(page, tag);
      await manageCases(page, tag, main);
      await securityCases(page, context, tag);
      await skillsCases(page, tag);
    } finally {
      await svc.stop();
    }
  });
}

/** The loop's cards, the opened steps and the opened summary stay in the window too. */
for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_loop_cards_${tag}`, async ({ page, context }) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    await login(context);
    const send = async (t: string, key = "Enter") => {
      await page.getByLabel("訊息").fill(t);
      await page.getByLabel("訊息").press(key);
    };
    const analysis = JSON.stringify({
      summary: "一直重複同一個動作",
      tried: "連續做了三次",
      why: "每次結果都一樣",
      methods: ["換個做法", "直接回答", "請使用者幫忙"],
      need: "不需要",
    });
    const svc = await loopService(
      (s, n) => {
        if (s.stuck) return { say: analysis };
        if (s.user.includes("限制"))
          return {
            call: [{ name: "wait", args: { seconds: 0.01 * (n + 1) } }],
          };
        if (s.user.includes("打轉"))
          return { call: [{ name: "now", args: {} }] };
        return s.results === 0
          ? { call: [{ name: "now", args: {} }], say: "查一下。" }
          : { say: "好了。" };
      },
      { summary: "目標：整理\n已經做完的：很多" },
    );
    try {
      const limited = await loopBot(context, `限${tag}`, svc, {
        "bot.max_steps": 2,
      });
      await page.goto(`/#/chat/${limited}`);
      await send("限制測試");
      const limit = page.getByRole("region", { name: "步數上限" });
      await expand(page, `${tag}-limit-card`, limit);
      await limit.getByRole("button", { name: "停止", exact: true }).click();
      await expect(limit).toHaveCount(0);

      const stuck = await loopBot(context, `卡${tag}`, svc);
      await page.goto(`/#/chat/${stuck}`);
      await send("打轉測試");
      const card = page.getByRole("region", { name: "卡住了" });
      await expand(page, `${tag}-stuck-card`, card);
      await card.getByRole("button", { name: "我來教你" }).click();
      await expand(page, `${tag}-stuck-teach`, card);
      await card.getByRole("button", { name: "停止", exact: true }).click();
      await expect(card).toHaveCount(0);

      const plain = await loopBot(context, `長${tag}`, svc);
      await page.goto(`/#/chat/${plain}`);
      // one at a time: a message sent while the last answer runs is queued
      // (Ctrl+Enter; plain Enter would cut in) and answered with the next one
      for (const [i, t] of ["第一", "第二", "第三"].entries()) {
        await send(`${t}次`, "Control+Enter");
        await expect(page.locator(".reply .text")).toHaveCount(i + 1);
        await expect(page.getByLabel("訊息")).toBeEnabled();
      }
      await page.locator(".ctx-chip").click();
      await expand(page, `${tag}-context-bar`, page.locator(".ctx-pop"));
      await page
        .locator(".ctx-pop")
        .getByRole("button", { name: "整理對話" })
        .click();
      const box = page.locator(".sum-box");
      await box.getByRole("button").click();
      await expand(page, `${tag}-summary-box`, box);
      await page.locator(".reply .text").first().hover();
      await page.locator(".msg-row:not(.user) .msg-more").first().click();
      await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
      await expand(page, `${tag}-steps-open`, page.locator(".steps").first());
    } finally {
      await svc.stop();
    }
  });
}

/** The permission gate's approval card, its rule draft and the rule dialog stay in the window. */
for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_gate_${tag}`, async ({ page, context }) => {
    await page.setViewportSize(size);
    await login(context);
    const svc = await loopService((_s, n) =>
      n % 2 === 0 ? { call: [{ name: "now", args: {} }] } : { say: "好了。" },
    );
    try {
      const bot = await loopBot(context, `門${tag}`, svc);
      // the template allows `now`; without that rule the card offers a draft
      const got = await context.request.get(`/api/gate/rules?bot=${bot}`);
      const { rules } = (await got.json()) as {
        rules: { id: number; category: string; target: string }[];
      };
      const own = rules.find(
        (r) => r.category === "tool" && r.target === "now",
      );
      await context.request.delete(`/api/gate/rules/${own?.id}`);
      await page.goto(`/#/chat/${bot}`);
      await page.getByLabel("訊息").fill("問");
      await page.getByLabel("訊息").press("Enter");
      const gate = page.getByRole("region", { name: "權限核准" });
      await expand(page, `${tag}-gate-card`, gate);
      await gate.getByRole("button", { name: "永遠允許這類" }).click();
      await expand(page, `${tag}-gate-draft`, gate);
      await gate.getByRole("button", { name: "返回" }).click();
      await gate.getByRole("button", { name: "這次拒絕" }).click();
      await expect(gate).toHaveCount(0);
      await page.goto(`/#/manage/bot/${bot}`);
      await page.getByRole("button", { name: "新增規則" }).click();
      const dlg = page.getByRole("dialog", { name: "新增規則" });
      await expand(page, `${tag}-gate-rule-dialog`, dlg);
    } finally {
      await svc.stop();
    }
  });
}

/** A file card's 看過了 list and the file preview stay in the window and off their openers. */
for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_file_cards_${tag}`, async ({ page, context }) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    await context.addInitScript(() =>
      localStorage.setItem(
        "anybot.tips.seen",
        JSON.stringify(["reply", "send"]),
      ),
    );
    await login(context);
    const work = `${process.cwd()}/../target/e2e-expand-work-${tag}`;
    const svc = await loopService((s) =>
      s.results === 0
        ? {
            call: [
              {
                name: "edit_file",
                args: { path: "a.txt", old_text: "", new_text: "你好" },
              },
              { name: "send_file", args: { path: "a.txt" } },
            ],
          }
        : { say: "交給你了。" },
    );
    try {
      const bot = await loopBot(context, `卡片${tag}`, svc, {
        "bot.tools.files": true,
        "bot.work_dir": work,
        "bot.permission_mode": "allow_all",
      });
      await page.goto(`/#/chat/${bot}`);
      await page.getByLabel("訊息").fill("給我檔案");
      await page.getByLabel("訊息").press("Enter");
      const card = page.locator(".fc").first();
      await expect(card).toBeVisible();
      const ticks = card.locator(".ticks");
      await ticks.click();
      await expand(
        page,
        `${tag}-file-views`,
        page.locator(".views-pop"),
        ticks,
      );
      await page.keyboard.press("Escape");
      await card.getByRole("button", { name: "a.txt" }).click();
      const preview = page.getByRole("dialog", { name: "a.txt" });
      await expand(page, `${tag}-file-preview`, preview);
      await preview.getByRole("button", { name: "關閉" }).click();
      await expect(preview).toHaveCount(0);
    } finally {
      await svc.stop();
    }
  });
}

for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_shared_ui_${tag}`, async ({ page, context }) => {
    await login(context);
    await page.setViewportSize(size);
    await designPopoverCases(page, tag);
    await wideDrawerCases(page, tag);
  });
}
