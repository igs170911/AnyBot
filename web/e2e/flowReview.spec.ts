import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { clearFlows, makeFlow } from "./flowsHelpers";
import { login, realBot, SCREENS } from "./helpers";

/** One account's post flow: write by the files, review by the same files, approve, post, remember. */

const DIR = path.join(SCREENS, "flows");

test.afterEach(async ({ context }) => clearFlows(context));

function reviewGraph(writer: number, reviewer: number) {
  // The files page has no upload API, so the material's ids point at nothing yet: the lines and
  // the order are what this spec shows (the engine tests prove the files reach both Bots).
  const files = ["persona.md", "memory.md", "rules.md"];
  return {
    nodes: [
      { id: 1, x: 0, y: 160, type: "trigger" },
      { id: 2, x: 330, y: 380, type: "material", files },
      {
        id: 3,
        x: 330,
        y: 0,
        type: "bot",
        bot: writer,
        task: "照人設、記憶、規則，寫一則 20 字內的貼文，只回貼文本身。",
        files: false,
      },
      {
        id: 4,
        x: 660,
        y: 160,
        type: "check",
        judge: { by: "bot", bot: reviewer },
        condition: "貼文不是空的、不超過 40 字",
      },
      {
        id: 5,
        x: 990,
        y: 40,
        type: "approve",
        prompt: "審查通過，要發文嗎？",
      },
      {
        id: 6,
        x: 1320,
        y: 40,
        type: "bot",
        bot: writer,
        task: "原文照發，發完只回「已發」。",
        files: false,
      },
      {
        id: 7,
        x: 1650,
        y: 40,
        type: "bot",
        bot: writer,
        task: "把這次發的內容記進記憶檔，只回「已記」。",
        files: false,
      },
      {
        id: 8,
        x: 1980,
        y: 40,
        type: "output",
        bot: null,
        notify: true,
        save: false,
        text: "已發文：{結果}",
      },
      {
        id: 9,
        x: 990,
        y: 380,
        type: "output",
        bot: null,
        notify: true,
        save: false,
        text: "審查沒過：{結果}",
      },
    ],
    edges: [
      { from: 1, to: 2 },
      { from: 2, to: 3 },
      { from: 2, to: 4 },
      { from: 3, to: 4 },
      { from: 4, to: 5, port: "yes" },
      { from: 4, to: 9, port: "no" },
      { from: 5, to: 6 },
      { from: 6, to: 7 },
      { from: 7, to: 8 },
    ],
    notes: [],
  };
}

test("review flow: the whole picture, waits at 等你確認, then runs through", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const writer = await realBot(context, "寫手");
  const reviewer = await realBot(context, "審查");
  const id = await makeFlow(
    context,
    "帳號發文審查",
    reviewGraph(writer, reviewer),
  );
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/automation/${id}`);
    await expect(page.locator("[data-card]")).toHaveCount(9);
    await page.screenshot({ path: `${DIR}/review-canvas-1440.png` });
    await page.getByRole("button", { name: "執行", exact: true }).click();
    await expect(page.getByText("等你確認：審查通過，要發文嗎？")).toBeVisible({
      timeout: 240_000,
    });
    await expect(page.locator('[data-card="6"]')).not.toContainText("完成");
    await page.screenshot({ path: `${DIR}/review-waiting-1440.png` });
    await page.getByRole("button", { name: "繼續" }).click();
    await expect(page.locator('[data-card="8"]')).toContainText("完成", {
      timeout: 240_000,
    });
    await expect(page.locator('[data-card="9"]')).not.toContainText("完成");
    await page.screenshot({ path: `${DIR}/review-done-1440.png` });
  } finally {
    await context.request.delete(`/api/bots/${writer}`);
    await context.request.delete(`/api/bots/${reviewer}`);
  }
});
