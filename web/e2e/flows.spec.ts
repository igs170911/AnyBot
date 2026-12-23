import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Locator, type Page, test } from "@playwright/test";
import {
  bigGraph,
  clearFlows,
  firstBot,
  makeFlow,
  morningGraph,
  savedFlow,
} from "./flowsHelpers";
import { login, realBot, SCREENS } from "./helpers";

/** The workflow canvas (wiki 18, #129). */

const DIR = path.join(SCREENS, "flows");
const DESK = { width: 1440, height: 900 };

// leave no workflow behind for the specs after this one
test.afterEach(async ({ context }) => clearFlows(context));

async function center(l: Locator) {
  const b = await l.boundingBox();
  if (!b) throw new Error("not on screen");
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
}

async function drag(page: Page, from: Locator, to: Locator) {
  const a = await center(from);
  const b = await center(to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2, { steps: 4 });
  await page.mouse.move(b.x, b.y, { steps: 4 });
  await page.mouse.up();
}

test("the canvas shows a workflow like the design: cards, lines, states, faded loose cards", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const id = await makeFlow(
    context,
    "Threads 晨報",
    morningGraph(await firstBot(context)),
  );
  await page.setViewportSize(DESK);
  await page.goto(`/#/automation/${id}`);
  await expect(page.getByRole("button", { name: "工作流選單" })).toContainText(
    "Threads 晨報",
  );
  await expect(page.locator("[data-card]")).toHaveCount(9);
  await expect(page.locator(".fl-note.sticky")).toHaveCount(2);
  // FR-wf-13
  await expect(page.locator('[data-card="9"]')).toHaveClass(/faded/);
  await expect(page.locator(".fl-edge")).toHaveCount(7);
  await expect(
    page.getByRole("button", { name: "執行", exact: true }),
  ).toBeVisible();
  await page.screenshot({ path: `${DIR}/canvas-1440.png` });
  // FR-wf-1: zoom stays between 20% and 200%
  for (let i = 0; i < 12; i++)
    await page.getByRole("button", { name: "放大" }).click();
  await expect(page.getByText("200%")).toBeVisible();
  for (let i = 0; i < 20; i++)
    await page.getByRole("button", { name: "縮小" }).click();
  await expect(page.getByText("20%", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "符合畫面" }).click();
  await expect(page.locator('[data-card="1"]')).toBeInViewport();
});

test("editing: add behind the selected card, refused lines, notes, search, Delete, drag", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  await page.setViewportSize(DESK);
  await page.goto("/#/automation");
  await page.getByRole("button", { name: "新建工作流" }).click();
  await expect(page.locator("[data-card]")).toHaveCount(1);
  const id = Number(page.url().split("/").pop());
  // FR-wf-3: the new card goes behind the selected trigger, with a line
  await page.locator('[data-card="1"]').click();
  await page.getByRole("button", { name: "新增節點" }).click();
  await page.getByRole("searchbox", { name: "找節點" }).fill("Bot");
  await page.getByRole("button", { name: "Bot 做事" }).click();
  await page.getByRole("button", { name: "新增節點" }).click();
  await page.getByRole("button", { name: "條件" }).click();
  await expect(page.locator("[data-card]")).toHaveCount(3);
  await expect
    .poll(async () => (await savedFlow(context, id)).graph.edges.length)
    .toBe(2);
  await page.getByRole("textbox", { name: "條件" }).fill("每則都有連結");
  await expect(page.locator('[data-card="3"]')).toContainText("每則都有連結");
  await page.screenshot({ path: `${DIR}/edit-inspector-1440.png` });
  // FR-wf-11: 否 back to the Bot card would close a circle
  await drag(
    page,
    page.locator('[data-card="3"] [data-port="no"]'),
    page.locator('[data-card="2"]'),
  );
  await expect(page.locator(".toast")).toContainText("連不起來：會繞成一圈");
  await expect(page.locator(".fl-edge")).toHaveCount(2);
  await page.screenshot({ path: `${DIR}/edit-refused-1440.png` });
  expect((await savedFlow(context, id)).graph.edges).toHaveLength(2);
  // FR-wf-14: a sticky note, written in right away
  await page.getByRole("button", { name: "便利貼" }).click();
  await page.mouse.click(500, 600);
  await page.keyboard.type("記得週末改時間");
  await expect
    .poll(async () => (await savedFlow(context, id)).graph.notes[0]?.text)
    .toBe("記得週末改時間");
  await page.getByRole("radio", { name: "綠" }).click();
  await expect(page.locator(".fl-note.sticky")).toContainText("— 你");
  await page.screenshot({ path: `${DIR}/edit-sticky-1440.png` });
  // FR-wf-1: search and Enter
  await page
    .getByRole("toolbar", { name: "畫布工具" })
    .getByRole("button", { name: "搜尋" })
    .click();
  await page.getByRole("searchbox", { name: "搜尋", exact: true }).fill("週末");
  await expect(page.locator(".fl-search-count")).toHaveText("1/1");
  await page.screenshot({ path: `${DIR}/edit-search-1440.png` });
  await page.keyboard.press("Escape");
  // FR-wf-1: drag a card, then Delete the condition
  const before =
    (await savedFlow(context, id)).graph.nodes.find((n) => n.id === 2)?.x ?? 0;
  const card = await center(page.locator('[data-card="2"] .fl-card-head'));
  await page.mouse.move(card.x, card.y);
  await page.mouse.down();
  await page.mouse.move(card.x + 120, card.y + 60, { steps: 5 });
  await page.mouse.up();
  await expect
    .poll(
      async () =>
        (await savedFlow(context, id)).graph.nodes.find((n) => n.id === 2)?.x,
    )
    .toBeGreaterThan(before + 50);
  await page.locator('[data-card="3"] .fl-card-head').click();
  await page.keyboard.press("Delete");
  await expect(page.locator("[data-card]")).toHaveCount(2);
  await expect
    .poll(async () => (await savedFlow(context, id)).graph.edges.length)
    .toBe(1);
});

test("running with a real model: the Bot card works, 等你確認 waits, 繼續 finishes, the log links the talk", async ({
  page,
  context,
}) => {
  test.setTimeout(240_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = await realBot(context, "工作流小幫手");
  const id = await makeFlow(context, "打招呼", {
    nodes: [
      { id: 1, x: 0, y: 0, type: "trigger" },
      {
        id: 2,
        x: 330,
        y: 0,
        type: "bot",
        bot,
        task: "只回一句：早安",
        files: false,
      },
      { id: 3, x: 660, y: 0, type: "approve", prompt: "要寄出嗎？" },
    ],
    edges: [
      { from: 1, to: 2 },
      { from: 2, to: 3 },
    ],
  });
  try {
    await page.setViewportSize(DESK);
    await page.goto(`/#/automation/${id}`);
    await page.getByRole("button", { name: "執行", exact: true }).click();
    // FR-wf-8, FR-wf-16
    await expect(page.getByText("等你確認：要寄出嗎？")).toBeVisible({
      timeout: 180_000,
    });
    await expect(page.locator('[data-card="2"]')).toContainText("完成");
    await expect(page.locator('[data-card="3"]')).toHaveClass(/waiting/);
    await page.screenshot({ path: `${DIR}/run-waiting-1440.png` });
    // a selected card's settings panel and the waiting strip never cover each other
    await page.locator('[data-card="3"]').click();
    const side = page.locator(".fl-side");
    await expect(side).toBeVisible();
    const strip = await page.locator(".fl-runbar").boundingBox();
    const panel = await side.boundingBox();
    expect(strip && panel && strip.y + strip.height <= panel.y).toBe(true);
    mkdirSync("../target/uifix-shots", { recursive: true });
    await page.screenshot({
      path: "../target/uifix-shots/flow-waiting-selected-1440.png",
    });
    await page.getByRole("button", { name: "繼續" }).click();
    await expect(page.getByText("等你確認：要寄出嗎？")).toHaveCount(0);
    await expect(page.locator('[data-card="3"]')).toContainText("完成");
    // FR-wf-19
    await page.getByRole("button", { name: "執行紀錄" }).click();
    const log = page.locator(".ui-drawer");
    await expect(log).toContainText("你按的");
    await expect(log.getByRole("link", { name: "打開對話" })).toHaveAttribute(
      "href",
      new RegExp(`#/automation/${id}/chat/${bot}/\\d+`),
    );
    await page.screenshot({ path: `${DIR}/run-log-1440.png` });
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
  }
});

test("a phone lists the workflows instead of the canvas", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  await makeFlow(
    context,
    "Threads 晨報",
    morningGraph(await firstBot(context)),
  );
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/automation");
  // FR-wf-2
  await expect(page.getByText("Threads 晨報")).toBeVisible();
  await expect(page.getByText(/畫布只在電腦上/)).toBeVisible();
  await expect(page.locator(".fl-board")).toHaveCount(0);
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(wide).toBeLessThanOrEqual(390);
  await page.screenshot({ path: `${DIR}/phone-390.png` });
});

test("200 cards and 100 sticky notes pan, zoom and drag at 50 frames a second or more", async ({
  page,
  context,
}) => {
  await login(context);
  const id = await makeFlow(context, "大的", bigGraph());
  await page.setViewportSize(DESK);
  await page.goto(`/#/automation/${id}`);
  await expect(page.locator("[data-card]")).toHaveCount(200);
  const board = await center(page.locator(".fl-board"));
  // the pointer goes straight to the browser: Playwright's own mouse records the page before and after
  // every step for its trace, which on 300 changed elements costs more than the canvas itself
  const cdp = await context.newCDPSession(page);
  const mouse = (p: Record<string, unknown>) =>
    cdp.send("Input.dispatchMouseEvent", {
      type: "mouseMoved",
      ...board,
      ...p,
    } as Parameters<typeof cdp.send<"Input.dispatchMouseEvent">>[1]);
  await mouse({});
  // NFR-wf-1: count the frames the page paints while the pointer keeps working
  type Rec = { __f: number[]; __run: boolean };
  const fps = async (act: (i: number) => Promise<unknown>) => {
    await page.evaluate(() => {
      const w = window as unknown as Rec;
      w.__f = [];
      w.__run = true;
      const tick = (t: number) => {
        w.__f.push(t);
        if (w.__run) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    for (let i = 0; i < 60; i++) await act(i);
    return page.evaluate(() => {
      const w = window as unknown as Rec;
      w.__run = false;
      const f = w.__f;
      return ((f.length - 1) * 1000) / ((f.at(-1) ?? 0) - (f[0] ?? 0));
    });
  };
  const wheel = (deltaX: number, deltaY: number, modifiers = 0) =>
    mouse({ type: "mouseWheel", deltaX, deltaY, modifiers });
  const pan = await fps(() => wheel(12, 8));
  // 2: Control held, which zooms
  const zoom = await fps((i) => wheel(0, i % 2 ? 20 : -20, 2));
  const card = await center(page.locator('[data-card="2"] .fl-card-head'));
  const press = { ...card, button: "left", clickCount: 1 };
  await mouse(card);
  await mouse({ ...press, type: "mousePressed", buttons: 1 });
  const drag = await fps((i) =>
    mouse({ x: card.x + i * 3, y: card.y + i, button: "left", buttons: 1 }),
  );
  await mouse({
    ...press,
    x: card.x + 177,
    y: card.y + 59,
    type: "mouseReleased",
  });

  console.log(
    `NFR-wf-1 fps: pan ${pan.toFixed(0)}, zoom ${zoom.toFixed(0)}, drag ${drag.toFixed(0)}`,
  );
  expect(Math.min(pan, zoom, drag)).toBeGreaterThanOrEqual(50);
});
