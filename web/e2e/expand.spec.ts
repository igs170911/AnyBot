import { expect, type Locator, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** 全部展開: every popover, menu, picker and dialog stays in the window and leaves its opener uncovered. */

const MARGIN = 8;

type Rect = { x: number; y: number; width: number; height: number };

const overlap = (a: Rect, b: Rect) =>
  Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x) > 1 &&
  Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y) > 1;

/** Screenshot the open thing, and assert it is inside the window and off its opener. */
async function expand(
  page: Page,
  name: string,
  pop: Locator,
  opener?: Locator,
  also: Locator[] = [],
) {
  await expect(pop.first()).toBeVisible();
  await page.waitForTimeout(150);
  const box = await pop.first().boundingBox();
  const view = page.viewportSize();
  if (!box || !view) throw new Error(`${name}: nothing to measure`);
  const where = `${name} ${JSON.stringify(box)} in ${view.width}x${view.height}`;
  expect(box.x, where).toBeGreaterThanOrEqual(MARGIN);
  expect(box.y, where).toBeGreaterThanOrEqual(MARGIN);
  expect(box.x + box.width, where).toBeLessThanOrEqual(view.width - MARGIN);
  expect(box.y + box.height, where).toBeLessThanOrEqual(view.height - MARGIN);
  for (const o of [...(opener ? [opener] : []), ...also]) {
    const ob = await o.first().boundingBox();
    if (ob)
      expect(overlap(box, ob), `${name} covers its neighbour`).toBe(false);
  }
  await page.screenshot({ path: `${SCREENS}/expand-${name}.png` });
}

async function dismiss(page: Page, pop: Locator) {
  await page.keyboard.press("Escape");
  if (await pop.first().isVisible()) {
    const v = page.viewportSize();
    await page.mouse.click((v?.width ?? 400) - 4, (v?.height ?? 600) / 2);
  }
  await expect(pop).toHaveCount(0);
}

const menu = (page: Page) => page.locator("[role=menu], [role=listbox]");

async function seed(context: Parameters<typeof login>[0], tag: string) {
  const svc = await fakeService({ pause: 6000, rich: "**粗** 文字" });
  await login(context);
  const main = await makeBot(context, `主角${tag}`, [svc]);
  await context.request.put(`/api/bots/${main}`, { data: { pinned: true } });
  for (let i = 1; i <= 14; i++) {
    const r = await context.request.post("/api/bots", {
      data: { name: `夥伴${tag}${String(i).padStart(2, "0")}` },
    });
    const { id } = (await r.json()) as { id: number };
    if (i <= 3)
      await context.request.put(`/api/bots/${id}`, { data: { pinned: true } });
  }
  await context.request.post("/api/groups", { data: { name: `工作${tag}` } });
  return { svc, main };
}

async function chatCases(page: Page, phone: boolean, tag: string) {
  const say = async (t: string) => {
    await page.getByLabel("訊息").fill(t);
    await page.getByLabel("訊息").press("Enter");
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

  // the send arrow's menu, with a queued line above the box
  await say("慢慢說");
  await expect(page.locator(".reply .text").last()).toHaveText("第一段");
  await say("排隊的話");
  await expect(page.locator("p.queued")).toBeVisible();
  await page.getByLabel("訊息").fill("馬上改");
  const arrow = page.getByRole("button", { name: "更多送法" });
  await arrow.click();
  await expand(page, `${tag}-send-menu`, menu(page), arrow, [
    page.locator("p.queued"),
  ]);
  await dismiss(page, menu(page));
  if (phone) await page.getByRole("button", { name: "選單" }).click();
}

async function railCases(page: Page, tag: string) {
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  const add = rail.getByRole("button", { name: "新增" });
  await add.click();
  await expand(page, `${tag}-rail-add`, menu(page), add);
  await dismiss(page, menu(page));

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
  const model = page.getByRole("button", { name: "主要模型" });
  await model.click();
  await expand(page, `${tag}-model-picker`, page.getByRole("listbox"), model);
  await page.keyboard.press("Escape");
  const headMore = page.getByRole("button", { name: "更多", exact: true });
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
      await chatCases(page, phone, tag);
      if (!phone) await railCases(page, tag);
      else {
        // the rail is a drawer on a phone
        await expect(page.locator(".rail.open")).toBeVisible();
        await railCases(page, tag);
      }
      await manageCases(page, tag, main);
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
    const send = async (t: string) => {
      await page.getByLabel("訊息").fill(t);
      await page.getByLabel("訊息").press("Enter");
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

      const plain = await loopBot(context, `長${tag}`, svc, {
        "bot.keep_messages": 2,
      });
      await page.goto(`/#/chat/${plain}`);
      for (const t of ["第一", "第二", "第三"]) {
        await send(`${t}次`);
        await expect(page.getByLabel("訊息")).toBeEnabled();
      }
      await expect(page.locator(".reply .text")).toHaveCount(3);
      await expand(page, `${tag}-context-bar`, page.locator(".ctx-row"));
      await page
        .locator(".ctx-bar")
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
