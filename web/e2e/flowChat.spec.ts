import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { clearFlows, makeFlow } from "./flowsHelpers";
import { login, realBot, SCREENS } from "./helpers";

/** The workflow tool in a chat, the canvas beside it (wiki 18 FR-wf-21 to 23, 17 FR-sch-19; #132). */

const DIR = path.join(SCREENS, "flowchat");
const DESK = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

// leave no workflow behind for the specs after this one
test.afterEach(async ({ context }) => clearFlows(context));

type Lit = { __lit?: number; __litId?: string };

/**
 * Count, in the page, every time a lit card shows (FR-wf-22): the glow lasts 2 s from the change, and a
 * check after the chat beside has loaded can come after it is gone on a busy computer.
 */
async function countLit(page: Page) {
  await page.addInitScript(() => {
    const w = window as unknown as Lit;
    w.__lit = 0;
    let on = false;
    new MutationObserver(() => {
      const lit = document.querySelectorAll<HTMLElement>(".fl-card.lit");
      const now = lit.length > 0;
      if (now && !on) w.__lit = (w.__lit ?? 0) + 1;
      const last = lit[lit.length - 1];
      if (last) w.__litId = last.dataset.card;
      on = now;
    }).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["class"],
    });
  });
}

const litSoFar = (page: Page) =>
  page.evaluate(() => (window as unknown as Lit).__lit ?? 0);

/** The card that was lit last. */
const lastLit = async (page: Page) =>
  page.locator(
    `[data-card="${await page.evaluate(() => (window as unknown as Lit).__litId)}"]`,
  );

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息").last();
  await box.fill(text);
  await box.press("Enter");
}

test("with no workflow the page reads like 日程: title, tabs, the empty state in the middle", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  await clearFlows(context);
  await page.setViewportSize(DESK);
  await page.goto("/#/automation");
  await expect(page.locator(".pg-head h1")).toHaveText("自動化");
  await expect(page.getByRole("radio", { name: "工作流" })).toBeChecked();
  const empty = page.locator(".fl-empty .ui-empty");
  await expect(empty).toContainText("還沒有工作流");
  const box = await empty.boundingBox();
  // in the middle of the content area, not on the header row
  expect(box && box.y > 300 && box.y < 600).toBeTruthy();
  await page.screenshot({ path: `${DIR}/empty-1440.png` });
});

test("a real Bot makes a workflow in the chat: the canvas opens beside it, its cards light, a schedule card can be edited and deleted", async ({
  page,
  context,
}) => {
  test.setTimeout(420_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = await realBot(context, "畫布小幫手");
  try {
    await page.setViewportSize(DESK);
    await countLit(page);
    await page.goto(`/#/chat/${bot}`);
    await expect(page).toHaveURL(new RegExp(`#/chat/${bot}/\\d+`));
    // FR-wf-21, FR-wf-22: the canvas opens with this conversation beside it
    await say(
      page,
      'Use the workflow tool right now: create a workflow named "晨報" with two bot steps (task "find today\'s news" and task "write a short summary") and one sticky note near step 2 that says "週末改十點？". Do not ask me anything.',
    );
    await expect(page).toHaveURL(
      new RegExp(`#/automation/\\d+/chat/${bot}/\\d+`),
      { timeout: 180_000 },
    );
    const side = page.locator(".fl-chat");
    await expect(side).toContainText("畫布小幫手");
    // a real model may add a step of its own: at least the trigger and the two asked for
    const cards = page.locator("[data-card]");
    await expect.poll(() => cards.count()).toBeGreaterThanOrEqual(3);
    const made = await cards.count();
    await expect.poll(() => litSoFar(page)).toBeGreaterThanOrEqual(1);
    // FR-wf-14: the Bot's sticky note is signed with its name
    await expect(page.locator(".fl-note.sticky")).toContainText("畫布小幫手");
    await page.screenshot({ path: `${DIR}/beside-lit-1440.png` });
    await expect(page.locator(".fl-card.lit")).toHaveCount(0, {
      timeout: 5000,
    });

    // typed beside the canvas: 「這個」 is the open one (FR-wf-22), the new card lights
    const before = await litSoFar(page);
    await say(
      page,
      "Use the workflow tool: add one output step at the end of this workflow that notifies me. Do not ask me anything.",
    );
    await expect
      .poll(() => cards.count(), { timeout: 180_000 })
      .toBeGreaterThan(made);
    await expect.poll(() => litSoFar(page)).toBeGreaterThan(before);
    // the new card is brought into view, left of the chat
    const chatLeft = (await side.boundingBox())?.x ?? 0;
    await expect
      .poll(async () => {
        const b = await (await lastLit(page)).boundingBox();
        return b ? b.x + b.width <= chatLeft : false;
      })
      .toBeTruthy();
    await page.screenshot({ path: `${DIR}/beside-edit-1440.png` });

    // FR-sch-19: made a schedule in the chat: a card with 改 and 刪除
    await say(
      page,
      'Use the workflow tool: edit this workflow so it runs on a schedule every day at 08:00 (schedule {"freq":"days","time":"08:00"}). Do not ask me anything.',
    );
    const card = side.locator(".sched-card").last();
    await expect(card).toContainText("每天", { timeout: 180_000 });
    await expect(card).toContainText("晨報");
    await page.screenshot({ path: `${DIR}/schedule-card-1440.png` });
    await card.getByRole("button", { name: "刪除" }).click();
    await expect(page.getByRole("dialog")).toContainText("刪除「晨報」？");
    await page.screenshot({ path: `${DIR}/schedule-delete-1440.png` });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "刪除" })
      .click();
    await page.getByRole("button", { name: "復原" }).click();
    await expect(card).toContainText("晨報");
    // 改 opens the canvas with this chat beside it
    await card.getByRole("button", { name: "改" }).click();
    await expect(page).toHaveURL(
      new RegExp(`#/automation/\\d+/chat/${bot}/\\d+`),
    );

    // 聊天 closes the chat beside the canvas and opens it again
    await page.getByRole("button", { name: "聊天", exact: true }).click();
    await expect(side).toHaveCount(0);
    await page.screenshot({ path: `${DIR}/canvas-alone-1440.png` });
    await page.getByRole("button", { name: "聊天", exact: true }).click();
    await expect(page.locator(".fl-chat")).toContainText("畫布小幫手");

    // the phone has no canvas: the chat shows the schedule card
    const thread = /chat\/\d+\/(\d+)/.exec(page.url())?.[1];
    await page.setViewportSize(PHONE);
    await page.goto(`/#/chat/${bot}/${thread}`);
    await expect(page.locator(".sched-card").last()).toBeVisible();
    await page.screenshot({ path: `${DIR}/schedule-card-390.png` });
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
  }
});

test("while a workflow runs, a click on the working Bot card shows its conversation beside the canvas, live", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  const shots = path.join(SCREENS, "..", "flowlive-shots");
  mkdirSync(shots, { recursive: true });
  await login(context);
  const bot = await realBot(context, "工作流直播");
  const id = await makeFlow(context, "看它做事", {
    nodes: [
      { id: 1, x: 0, y: 0, type: "trigger" },
      {
        id: 2,
        x: 330,
        y: 0,
        type: "bot",
        bot,
        task: "Write a story of about 1500 words about a lighthouse keeper.",
        files: false,
      },
      {
        id: 3,
        x: 660,
        y: 0,
        type: "bot",
        bot,
        task: "Summarize the story in one sentence.",
        files: false,
      },
      { id: 4, x: 990, y: 0, type: "approve", prompt: "要寄出嗎？" },
    ],
    edges: [
      { from: 1, to: 2 },
      { from: 2, to: 3 },
      { from: 3, to: 4 },
    ],
  });
  try {
    await page.setViewportSize(DESK);
    await page.goto(`/#/automation/${id}`);
    await page.getByRole("button", { name: "執行", exact: true }).click();
    const first = page.locator('[data-card="2"]');
    // the step's conversation is known as soon as the Bot starts, not only when it is done
    await expect(first.locator("[data-step]")).toContainText("進行中", {
      timeout: 60_000,
    });
    // click at once: husky is fast, and a screenshot first can let the step finish under suite load
    await first.locator(".fl-card-title").click();
    await expect(page).toHaveURL(
      new RegExp(`#/automation/${id}/chat/${bot}/\\d+`),
    );
    const side = page.locator(".fl-chat");
    await expect(side).toContainText("工作流直播");
    await expect(side).toContainText("lighthouse keeper");
    // watched, not edited: no settings panel, and the card stays in sight left of the chat
    await expect(page.getByRole("button", { name: "試跑這一步" })).toHaveCount(
      0,
    );
    const chatLeft = (await side.boundingBox())?.x ?? 0;
    await expect
      .poll(async () => {
        const b = await first.boundingBox();
        return b ? b.x + b.width <= chatLeft : false;
      })
      .toBeTruthy();
    // the answer grows while the card still says 進行中
    const grown = async () => ((await side.textContent()) ?? "").length;
    const before = await grown();
    await expect
      .poll(grown, { timeout: 120_000 })
      .toBeGreaterThan(before + 200);
    await page.screenshot({ path: `${shots}/watching-1440.png` });
    const firstThread = /chat\/\d+\/(\d+)/.exec(page.url())?.[1];

    // the next Bot's pill opens its own conversation
    const second = page.locator('[data-card="3"] [data-step]');
    await expect(second).toBeVisible({ timeout: 180_000 });
    await second.click();
    await expect
      .poll(() => /chat\/\d+\/(\d+)/.exec(page.url())?.[1])
      .not.toBe(firstThread);
    await expect(side).toContainText("Summarize the story");
    await expect(page.getByText("等你確認：要寄出嗎？")).toBeVisible({
      timeout: 180_000,
    });
    await page.screenshot({ path: `${shots}/second-done-1440.png` });

    // a finished card opens from its pill, and the log opens a step beside the canvas too
    await page.getByRole("button", { name: "符合畫面" }).click();
    await first.locator("[data-step]").click();
    await expect(page).toHaveURL(new RegExp(`/chat/${bot}/${firstThread}$`));
    await page.getByRole("button", { name: "執行紀錄" }).click();
    const links = page
      .locator(".ui-drawer")
      .getByRole("link", { name: "打開對話" });
    await expect(links.first()).toHaveAttribute(
      "href",
      new RegExp(`#/automation/${id}/chat/${bot}/\\d+`),
    );
    await page.screenshot({ path: `${shots}/log-1440.png` });
    await links.last().click();
    await expect(page.locator(".ui-drawer")).toHaveCount(0);
    await expect(side).toBeVisible();

    // a phone links the steps to the normal chat
    await page.setViewportSize(PHONE);
    await page.goto("/#/automation");
    await page.reload();
    const step = page.getByRole("link", { name: /lighthouse/ });
    await expect(step).toHaveAttribute(
      "href",
      new RegExp(`#/chat/${bot}/${firstThread}$`),
    );
    await page.screenshot({ path: `${shots}/phone-390.png` });
    await page.goto(`/#/automation/${id}`);
    await page.setViewportSize(DESK);
    await page.getByRole("button", { name: "停止" }).first().click();
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
  }
});
