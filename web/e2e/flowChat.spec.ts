import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { clearFlows } from "./flowsHelpers";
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
